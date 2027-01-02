//! Checks in an Auto chat (U1, U2, U5 to U7, C9, P5, O3-A17): T-O3-63 to 68, 73 to 75, 81, 98, 99, 14's Auto row, 19's prompt rows and 20's switch to Auto.

use serde_json::{Value, json};
use svapna_policy::Mode;
use svapna_protocol::{AUTO_NOTICE_VERSION, ProjectCheck};

use crate::c_checks::{could_not_start, junction};
use crate::h::*;

const TARGET_CHANGED: &str = "a file it runs changed while the user was being asked about it";

/// A check whose command is exactly `command`, so an agent's call can have its action key.
pub fn plain(name: &str, command: &str) -> ProjectCheck {
    ProjectCheck {
        name: name.to_owned(),
        command: command.to_owned(),
        folder: ".".to_owned(),
        timeout_minutes: 10,
    }
}

/// Commits `files` to the checkout, so every later clone's baseline holds them.
pub fn commit(g: &G, files: &[(&str, String)]) {
    for (rel, text) in files {
        let path = g.w.repo.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }
    git(&g.w.repo, &["add", "-A"]);
    git(&g.w.repo, &["commit", "-q", "-m", "scripts"]);
}

/// A script that says it started, waits for its [`G::release`], and passes once the mark `ok` is there.
pub fn script(g: &G, name: &str) -> String {
    format!(
        "#!/bin/sh\n# v1\n{}\n[ -e {} ]\n",
        g.waiting(name),
        g.at("ok")
    )
}

/// The agent's edit of one of those scripts.
pub fn changes(path: &str) -> Reply {
    calls(&[ed(path, "# v1", "# v2")])
}

pub fn runs(g: &G, name: &str) -> usize {
    g.marked_text(&format!("{name}.started")).lines().count()
}

pub fn set_ok(g: &G) {
    std::fs::write(g.mark("ok"), "").expect("ok");
}

pub async fn auto_chat(g: &G, c: &mut Client) -> Chat {
    let chat = g.chat(c).await;
    g.mode(c, &chat, "auto").await;
    chat
}

/// The run's events up to its next gate prompt, which is last; an agent's own shell prompts are answered `first`, its others allowed.
pub async fn gate_ask(c: &mut Client, chat: &Chat, first: &str) -> (Vec<(u64, Value)>, Value) {
    let mut seen = Vec::new();
    loop {
        let n = c
            .chat_event(&chat.id, std::time::Duration::from_secs(60))
            .await
            .unwrap_or_else(|| panic!("no gate prompt: {seen:#?}"));
        let e = n["event"].clone();
        seen.push((n["seq"].as_u64().expect("seq"), e.clone()));
        if e["type"] == "permissionAsked" {
            if e["gateCheck"].is_object() {
                return (seen, e);
            }
            let shell = e["tool"] == "run_shell";
            say_to(c, chat, &e, if shell { first } else { "allowOnce" }).await;
        }
        assert!(
            e["type"] != "taskState" || e["state"] == "running",
            "the run ended: {seen:#?}"
        );
    }
}

/// Starts a run with `replies` and waits for its first gate prompt.
pub async fn to_gate(
    g: &G,
    c: &mut Client,
    chat: &Chat,
    replies: Vec<Reply>,
    first: &str,
) -> (Vec<(u64, Value)>, Value) {
    g.begin(c, chat, replies).await;
    gate_ask(c, chat, first).await
}

pub async fn say_to(c: &mut Client, chat: &Chat, ask: &Value, with: &str) {
    let r = answer(c, &chat.id, ask, with).await;
    assert!(r.get("result").is_some(), "permission.answer: {r}");
}

/// The chat's gate prompts as stored.
pub fn asks(g: &G, chat: &Chat) -> Vec<Value> {
    recs(&g.d, &chat.id, "permissionAsked")
        .into_iter()
        .filter(|r| r["gateCheck"].is_object())
        .collect()
}

/// The stored answer to `ask`.
pub fn answer_to(g: &G, chat: &Chat, ask: &Value) -> Value {
    recs(&g.d, &chat.id, "permissionAnswered")
        .into_iter()
        .find(|r| r["askId"] == ask["askId"])
        .unwrap_or_else(|| panic!("no answer to {ask}"))
}

pub fn pins(answer: &Value) -> Vec<String> {
    let pins = answer["pins"].as_array().cloned().unwrap_or_default();
    pins.iter().map(|p| word(&p["path"])).collect()
}

/// An allow whose re-check failed pins and lifts nothing (Z21).
#[track_caller]
pub fn lifted_nothing(answer: &Value) {
    assert_eq!(answer["answer"], "allowOnce");
    assert_eq!(answer.get("actionKey"), None, "{answer}");
    assert_eq!(answer.get("pins"), None, "{answer}");
}

/// Whether a `ScriptView` is of the clone's file `path`, or of a path as the command has it.
pub fn shows(view: &Value, path: &str) -> bool {
    word(&view["path"]).replace('\\', "/").ends_with(path)
}

/// U2's stop for scripts Auto doesn't know, with the views' paths.
#[track_caller]
fn unpinned(ask: &Value, name: &str, paths: &[&str]) {
    assert_eq!(ask["stop"]["kind"], "structural", "{ask}");
    assert_eq!(ask["reasons"], json!(["unpinnedRun"]), "{ask}");
    assert_eq!(ask["gateCheck"]["name"], name, "{ask}");
    let views = ask["scripts"].as_array().cloned().unwrap_or_default();
    assert_eq!(views.len(), paths.len(), "{ask}");
    for (view, path) in views.iter().zip(paths) {
        assert!(shows(view, path), "{path}: {ask}");
    }
}

/// T-O3-63, 75 (U1, U2, U6, U7, P5, N2, N3, A3 P3, P10, S2, S5, S6, O3-A17): a changed script asks before it runs, with what the user needs to judge it; Allow once runs it held and pins it, so the next run doesn't ask.
#[tokio::test]
async fn t63_a_changed_script_asks_once() {
    let g = G::new("t63");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let check = ck("t", "./scripts/test.sh");
    g.set(&mut c, &chat, &cfg(vec![check.clone()], vec![]))
        .await;
    let replies = vec![changes("scripts/test.sh"), fin("x"), say("it failed")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    unpinned(&ask, "t", &["scripts/test.sh"]);
    let finish = recs(&g.d, &chat.id, "toolCall").pop().expect("a call");
    assert_eq!(finish["name"], "finish_task");
    assert_eq!(ask["callId"], finish["callId"]);
    assert_eq!(ask["summary"], check.command);
    assert_eq!(ask["gateCheck"], json!({ "layer": "tests", "name": "t" }));
    let view = &ask["scripts"][0];
    assert_eq!(view["diffAgainst"], "baseline", "{view}");
    let diff = view["diff"].as_array().expect("diff");
    let line = |op: &str| diff.iter().find(|l| l["op"] == op).expect(op).to_string();
    assert!(line("add").contains("# v2") && line("del").contains("# v1"));
    assert_eq!(ev[ev.len() - 2].1["type"], "gateProgress", "Z20");
    let listed = info(&mut c, &chat.id).await;
    assert_eq!(listed["pendingAskId"], ask["askId"], "{listed}");
    assert_eq!(listed["pendingAskMode"], "auto", "{listed}");
    let file = chat.clone.join("scripts/test.sh");
    assert!(writable(&file), "nothing is held while it waits");
    assert_eq!(runs(&g, "s"), 0);

    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.started(&mut c, &chat, "s").await);
    assert!(!writable(&file), "N3: held while it runs");
    g.release("s");
    ev.extend(g.rest(&mut c, &chat).await);
    assert!(writable(&file), "let go");
    let answer = answer_to(&g, &chat, &ask);
    assert_eq!(answer["answer"], "allowOnce");
    assert!(answer["actionKey"].is_string(), "{answer}");
    assert_eq!(pins(&answer), ["scripts/test.sh"]);

    set_ok(&g);
    g.d.tt.push(fin("again"));
    ev.extend(g.go(&mut c, &chat).await);
    assert_eq!(end_state(&ev)["state"], "finished");
    assert_eq!((runs(&g, "s"), asks(&g, &chat).len()), (2, 1));
    let progress = of_type(&ev, "gateProgress").len();
    assert_eq!(progress, 2, "Z30: one for each check, prompt or not");
    assert_eq!(g.auto.fj.calls(), 0, "U6");
    g.audit_asked(&chat, &ev);
}

/// T-O3-63, 81, 82 (U1, U2, W2, O3-A17): checks whose scripts are as the project has them run in Auto with no prompt, each after one engine report.
#[tokio::test]
async fn t63_known_checks_do_not_ask() {
    let g = G::new("t63k");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    set_ok(&g);
    g.release("s");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let config = cfg(
        vec![ck("t", "./scripts/test.sh"), g.mk("m")],
        vec![ck("c", "bash scripts/test.sh"), g.mk("n")],
    );
    g.set(&mut c, &chat, &config).await;
    let ev = g.task(&mut c, &chat, []).await;
    assert_eq!(end_state(&ev)["state"], "finished");
    assert_eq!(g.marked_text("order"), "m\nn\n");
    assert_eq!(runs(&g, "s"), 2);
    assert_eq!(g.auto.take_shell_calls(), [(Mode::Auto, true); 4]);
    assert_eq!(g.mirror(&chat)["ran"], true);
    assert_eq!(g.auto.fj.calls(), 0, "U6");
    g.audit(&chat, &ev);
}

/// T-O3-64 (U2, Z6, Q8): a deny rule and a secret file on the check's line decide nothing; the changed script still asks, and runs held.
#[tokio::test]
async fn t64_rules_decide_nothing() {
    let g = G::new("t64");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    set_ok(&g);
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let rule = crate::h24::shell_rule(1, "deny", &["./scripts/test.sh"]);
    crate::h24::write_rules(g.d.home(), &chat.project, &format!("v = 1\n\n{rule}"));
    crate::h24::acknowledge(&g.d, &mut c, &chat.project).await;
    let check = ck("t", "./scripts/test.sh .env");
    g.set(&mut c, &chat, &cfg(vec![check], vec![])).await;
    let replies = vec![changes("scripts/test.sh"), fin("x")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    unpinned(&ask, "t", &["scripts/test.sh"]);
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.started(&mut c, &chat, "s").await);
    assert!(!writable(&chat.clone.join("scripts/test.sh")));
    g.release("s");
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(end_state(&ev)["state"], "finished");
    assert_eq!(pins(&answer_to(&g, &chat, &ask)), ["scripts/test.sh"]);
    g.audit_asked(&chat, &ev);
}

/// T-O3-65, 19 (U2, Z20, Z21, Z30, C8): two prompts in one run share the call id, have their own ask ids and each come after their check's one progress record.
#[tokio::test]
async fn t65_two_prompts_in_one_run() {
    let g = G::new("t65");
    let files = [
        ("scripts/a.sh", script(&g, "a")),
        ("scripts/b.sh", script(&g, "b")),
    ];
    commit(&g, &files);
    set_ok(&g);
    g.release("a");
    g.release("b");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let checks = vec![ck("a", "./scripts/a.sh"), ck("b", "./scripts/b.sh")];
    g.set(&mut c, &chat, &cfg(checks, vec![])).await;
    let edits = calls(&[
        ed("scripts/a.sh", "# v1", "# v2"),
        ed("scripts/b.sh", "# v1", "# v2"),
    ]);
    let (mut ev, one) = to_gate(&g, &mut c, &chat, vec![edits, fin("x")], "deny").await;
    unpinned(&one, "a", &["scripts/a.sh"]);
    say_to(&mut c, &chat, &one, "allowOnce").await;
    let (more, two) = gate_ask(&mut c, &chat, "deny").await;
    ev.extend(more);
    unpinned(&two, "b", &["scripts/b.sh"]);
    assert_eq!(one["callId"], two["callId"]);
    assert_ne!(one["askId"], two["askId"]);
    assert_eq!((runs(&g, "a"), runs(&g, "b")), (1, 0));
    let late = answer(&mut c, &chat.id, &one, "allowOnce").await;
    assert!(late.get("error").is_some(), "{late}");
    assert_eq!(runs(&g, "b"), 0, "the first answer is not the second's");
    say_to(&mut c, &chat, &two, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!((runs(&g, "a"), runs(&g, "b")), (1, 1));
    let order: Vec<(String, String)> = ev
        .iter()
        .filter(|(_, e)| e["type"] == "gateProgress" || e["gateCheck"].is_object())
        .map(|(_, e)| {
            let name = e.get("name").unwrap_or(&e["gateCheck"]["name"]);
            (word(&e["type"]), word(name))
        })
        .collect();
    let want = [
        ("gateProgress", "a"),
        ("permissionAsked", "a"),
        ("gateProgress", "b"),
        ("permissionAsked", "b"),
    ]
    .map(|(a, b)| (a.to_owned(), b.to_owned()));
    assert_eq!(order, want);
    g.audit_asked(&chat, &ev);
}

/// T-O3-66 (U2, C6, Z21, A3 P5): a script changed while its prompt waited doesn't run on that answer; the check fails as `targetChanged`, nothing is pinned or denied, and the next run asks afresh.
#[tokio::test]
async fn t66_changed_while_the_prompt_waited() {
    let g = G::new("t66");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    set_ok(&g);
    g.release("s");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let tests = vec![ck("t", "./scripts/test.sh"), g.mk("later")];
    g.set(&mut c, &chat, &cfg(tests, vec![g.mk("c")])).await;
    let replies = vec![changes("scripts/test.sh"), fin("x"), say("it failed")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    let file = chat.clone.join("scripts/test.sh");
    let text = std::fs::read_to_string(&file).expect("read");
    std::fs::write(&file, text.replace("# v2", "# v3")).expect("write");
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    lifted_nothing(&answer_to(&g, &chat, &ask));
    could_not_start(&g, &chat, "t");
    let (_, text) = g.answers(&chat).pop().expect("an answer");
    assert!(text.contains(TARGET_CHANGED), "{text}");
    assert_eq!(runs(&g, "s"), 0);
    assert!(!g.marked("order"));
    let end = g.finished(&chat).pop().expect("an end");
    assert_eq!(end["layers"].as_array().map(Vec::len), Some(1), "{end}");
    assert_eq!(end["layers"][0]["state"], "failed", "never `notRun`: {end}");
    let book = g.seams.book().expect("book");
    assert_eq!(book.failed_runs(&g.task_id(&chat)), 1);

    let (more, ask) = to_gate(&g, &mut c, &chat, vec![fin("again")], "deny").await;
    ev.extend(more);
    unpinned(&ask, "t", &["scripts/test.sh"]);
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(runs(&g, "s"), 1);
    assert_eq!(pins(&answer_to(&g, &chat, &ask)), ["scripts/test.sh"]);
    g.audit_asked(&chat, &ev);
}

/// T-O3-67, 68 (U2, N3, A3 S1, S2, S5): a script outside the clone asks at every run and is never pinned; a check's known files are held until its run ends, and no longer.
#[tokio::test]
async fn t67_outside_the_clone_and_t68_held() {
    let g = G::new("t67");
    let files = [
        ("scripts/a.sh", script(&g, "a")),
        ("scripts/b.sh", script(&g, "b")),
    ];
    commit(&g, &files);
    set_ok(&g);
    g.release("b");
    let tool = g.w.base.join("tools").join("lint.sh");
    std::fs::create_dir_all(tool.parent().expect("parent")).expect("tools");
    std::fs::write(&tool, "#!/bin/sh\necho linted\n").expect("tool");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let lint = ck("lint", &format!("'{}'", posix(&tool)));
    g.set(&mut c, &chat, &cfg(vec![lint, fail("f")], vec![]))
        .await;
    let edit = calls(&[ed("src/a.txt", "a2", "A2")]);
    let mut replies = vec![edit, fin("x"), say("it failed")];
    for round in 1..=2 {
        let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
        assert_eq!(ask["reasons"], json!(["unpinnedRun"]), "{ask}");
        say_to(&mut c, &chat, &ask, "allowOnce").await;
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(pins(&answer_to(&g, &chat, &ask)), Vec::<String>::new());
        let ended = g.outcomes(&chat);
        let ran = ended.iter().filter(|(n, o)| n == "lint" && o == "passed");
        assert_eq!(ran.count(), round);
        replies = vec![fin("again"), say("it failed")];
        g.audit_asked(&chat, &ev);
    }

    let both = ck("both", "bash scripts/a.sh && bash scripts/b.sh");
    let config = allowing(10, cfg(vec![both, g.wait("w")], vec![]));
    g.set(&mut c, &chat, &config).await;
    let held = ["scripts/a.sh", "scripts/b.sh"].map(|f| chat.clone.join(f));
    let can_write = || held.each_ref().map(|f| writable(f));
    g.begin(&mut c, &chat, vec![fin("held")]).await;
    let mut ev = g.started(&mut c, &chat, "a").await;
    assert_eq!(can_write(), [false; 2]);
    g.release("a");
    ev.extend(g.started(&mut c, &chat, "w").await);
    assert_eq!(can_write(), [true; 2], "its run is over");
    g.release("w");
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(asks(&g, &chat).len(), 2, "known files ask nothing");
    g.audit_asked(&chat, &ev);
}

/// T-O3-63 (U2, A1 V2): a changed script in a command svapna can't fully read asks, is pinned, and then doesn't ask.
#[tokio::test]
async fn t63_a_command_not_fully_parsed() {
    let g = G::new("t63u");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    g.release("s");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let check = ck("t", "bash ./scripts/test.sh $X");
    g.set(&mut c, &chat, &cfg(vec![check], vec![])).await;
    let replies = vec![changes("scripts/test.sh"), fin("x"), say("it failed")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    unpinned(&ask, "t", &["scripts/test.sh"]);
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(pins(&answer_to(&g, &chat, &ask)), ["scripts/test.sh"]);
    set_ok(&g);
    g.d.tt.push(fin("again"));
    ev.extend(g.go(&mut c, &chat).await);
    assert_eq!((runs(&g, "s"), asks(&g, &chat).len()), (2, 1));
    g.audit_asked(&chat, &ev);
}

/// T-O3-63 (U2, A1 S2c, Paril 20 Dec): in a command svapna can't fully read, an interpreter outside the clone named by its full path asks nothing; one inside the clone, and a changed script given to the outside one, still do.
#[tokio::test]
async fn t63_an_interpreter_by_its_path() {
    let g = G::new("t63i");
    commit(&g, &[("scripts/test.sh", script(&g, "s"))]);
    let text = format!("#!/bin/sh\necho \"$*\" >> {}\n", g.at("args"));
    let outside = g.w.base.join("tools").join("python");
    std::fs::create_dir_all(outside.parent().expect("parent")).expect("tools");
    std::fs::write(&outside, &text).expect("outside");
    let python = format!("'{}'", posix(&outside));
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    std::fs::create_dir_all(chat.clone.join("build")).expect("build");
    std::fs::write(chat.clone.join("build/python"), &text).expect("inside");
    let tests = vec![ck("out", &format!("{python} -m checks")), fail("f")];
    g.set(&mut c, &chat, &cfg(tests, vec![])).await;
    let replies = vec![changes("scripts/test.sh"), fin("x"), say("it failed")];
    g.begin(&mut c, &chat, replies).await;
    let ev = g.rest(&mut c, &chat).await;
    assert_eq!(g.marked_text("args"), "-m checks\n");
    g.audit(&chat, &ev);
    for (name, command, file) in [
        ("in", "./build/python -m checks".to_owned(), "build/python"),
        (
            "script",
            format!("{python} scripts/test.sh $X"),
            "scripts/test.sh",
        ),
    ] {
        let before = asks(&g, &chat).len();
        let config = cfg(vec![ck(name, &command), fail("f")], vec![]);
        let ev = g.retry(&mut c, &chat, &config, true).await;
        let asked = asks(&g, &chat);
        assert_eq!(asked.len(), before + 1, "{name}");
        unpinned(&asked[before], name, &[file]);
        assert_eq!(pins(&answer_to(&g, &chat, &asked[before])), [file]);
        g.audit_asked(&chat, &ev);
    }
}

/// T-O3-63 (U2, O3-A17, Paril 22 Dec): an argument no file name can hold asks nothing, on this run or the next.
#[tokio::test]
async fn t63_an_argument_no_file_name_can_hold() {
    let g = G::new("t63n");
    let files = [("ok.sh", "exit 0\n"), ("ok.py", "pass\n")];
    commit(&g, &files.map(|(name, text)| (name, text.to_owned())));
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let rows = [
        ("pipe", "grep -E 'a|b' src/a.txt"),
        ("star", "grep 'a*' src/a.txt"),
        ("question", "grep -E 'a?' src/a.txt"),
        ("less", "grep -v '<b' src/a.txt"),
        ("greater", "grep -v 'b>' src/a.txt"),
        ("quote", "grep -v '\"b\"' src/a.txt"),
        ("after a script", "bash ok.sh 'a*'"),
        ("after a python script", "python ok.py 'a*' || true"),
        ("after a module", "python -m this 'a*' || true"),
        ("after inline text", "bash +c 'exit 0' 'a*'"),
    ];
    let mut tests: Vec<ProjectCheck> = rows.iter().map(|(n, command)| ck(n, command)).collect();
    tests.push(fail("f"));
    let config = cfg(tests, vec![]);
    g.set(&mut c, &chat, &config).await;
    let mut ev = g.task(&mut c, &chat, [say("it failed")]).await;
    ev.extend(g.retry(&mut c, &chat, &config, true).await);
    assert_eq!(asks(&g, &chat), Vec::<Value>::new());
    let one_run = rows
        .iter()
        .map(|(n, _)| ((*n).to_owned(), "passed".to_owned()));
    let one_run: Vec<_> = one_run
        .chain([("f".to_owned(), "failed".to_owned())])
        .collect();
    assert_eq!(g.outcomes(&chat), [one_run.clone(), one_run].concat());
    g.audit(&chat, &ev);
}

/// T-O3-63 (U2, O3-A17, Paril 22 Dec): a script or command word with such a character, and an argument that is a link to a remote target, ask on every run and are never pinned.
#[tokio::test]
async fn t63_a_run_word_or_a_remote_link_still_asks() {
    let mut g = G::new("t63w");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let build = chat.clone.join("build");
    std::fs::create_dir_all(&build).expect("build");
    g.w.root.junction(&build.join("far").to_string_lossy(), FAR);
    let rows = [
        ("bash", "bash 'x*.sh' || true"),
        ("python", "python 'x*.py' || true"),
        ("bash option", "bash -x 'x*.sh' || true"),
        ("python option", "python -u 'x*.py' || true"),
        ("bash option value", "bash -o pipefail 'x*.sh' || true"),
        ("python option value", "python -W ignore 'x*.py' || true"),
        ("bash plus option", "bash +x 'x*.sh' || true"),
        ("bash plus value", "bash +o pipefail 'x*.sh' || true"),
        ("python plus name", "python '+*.py' || true"),
        ("command", "'./x*.sh' || true"),
        ("link", "grep a build/far || true"),
    ];
    let mut tests: Vec<ProjectCheck> = rows.iter().map(|(n, command)| ck(n, command)).collect();
    tests.push(fail("f"));
    let config = cfg(tests, vec![]);
    g.set(&mut c, &chat, &config).await;
    let mut ev = g.task(&mut c, &chat, [say("it failed")]).await;
    ev.extend(g.retry(&mut c, &chat, &config, true).await);
    let asked = asks(&g, &chat);
    let names: Vec<String> = asked
        .iter()
        .map(|a| word(&a["gateCheck"]["name"]))
        .collect();
    let one_run = rows.map(|(n, _)| n);
    assert_eq!(names, [one_run, one_run].concat());
    for ask in &asked {
        assert_eq!(ask["stop"]["kind"], "structural", "{ask}");
        assert_eq!(ask["reasons"], json!(["unpinnedRun"]), "{ask}");
        assert_eq!(pins(&answer_to(&g, &chat, ask)), Vec::<String>::new());
    }
    g.audit_asked(&chat, &ev);
}

/// A remote target that New-Item accepts; nothing in it is written or run.
const FAR: &str = r"\\localhost\C$\Windows";

/// T-O3-98 (U2, C6): a check asks on every run while the engine refuses or can't follow a path in its command, with nothing pinned; an option with a path doesn't ask.
#[tokio::test]
async fn t98_a_path_svapna_cannot_follow() {
    let mut g = G::new("t98");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let build = chat.clone.join("build");
    std::fs::create_dir_all(&build).expect("build");
    g.w.root.junction(&build.join("far").to_string_lossy(), FAR);
    junction(&build.join("near"), &chat.clone.join("src"));
    let links = std::os::windows::fs::symlink_dir(FAR, build.join("sd")).is_ok()
        && std::os::windows::fs::symlink_file(format!(r"{FAR}\t.sh"), build.join("t.sh")).is_ok();
    if !links {
        println!("SKIPPED the symbolic link rows: this machine can't make one");
    }
    let failing = cfg(vec![fail("f")], vec![]);
    g.set(&mut c, &chat, &allowing(10, failing)).await;
    let ev = g.task(&mut c, &chat, [say("it failed")]).await;
    g.audit(&chat, &ev);
    let mut rows = vec![
        ("./build/far/t.sh", "", false),
        ("./build/near/../t2.sh", "", true),
    ];
    if links {
        rows.push(("./build/sd/t.sh", " .env", true));
        rows.push(("./build/t.sh", "", true));
    }
    for (path, rest, shown) in rows {
        let row = format!("{path}{rest}");
        let check = ck("t", &format!("bash {path}{rest} || true"));
        let config = cfg(vec![check, fail("f")], vec![]);
        for round in 0..2 {
            let before = asks(&g, &chat).len();
            let ev = g.retry(&mut c, &chat, &config, true).await;
            let asked = asks(&g, &chat);
            assert_eq!(asked.len(), before + 1, "{row}, run {round}");
            let ask = &asked[before];
            unpinned(ask, "t", &[path][..usize::from(shown)]);
            let view = json!([{ "path": path, "unheld": "link" }]);
            assert!(!shown || ask["scripts"] == view, "{row}: {ask}");
            assert_eq!(pins(&answer_to(&g, &chat, ask)), Vec::<String>::new());
            let ran = &g.outcomes(&chat)[(before + 1) * 2 - 1];
            assert_eq!(ran, &("t".to_owned(), "passed".to_owned()), "{row}");
            g.audit_asked(&chat, &ev);
        }
    }
    let before = asks(&g, &chat).len();
    let check = ck("t", "pytest --basetemp=/tmp/x || true");
    let config = cfg(vec![check, fail("f")], vec![]);
    let ev = g.retry(&mut c, &chat, &config, true).await;
    assert_eq!(asks(&g, &chat).len(), before);
    g.audit_asked(&chat, &ev);
}

/// T-O3-98 (U2, C6, Z21): such a path that appears or goes while the prompt waits is a changed target.
#[tokio::test]
async fn t98_the_path_changes_while_the_prompt_waits() {
    let mut g = G::new("t98w");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let dir = chat.clone.join("build").join("d");
    let real = || {
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("t.sh"), "echo t\n").expect("script");
    };
    real();
    let check = ck("t", "bash ./build/d/t.sh");
    g.set(&mut c, &chat, &cfg(vec![check], vec![])).await;
    let edit = calls(&[ed("src/a.txt", "a2", "A2")]);
    let replies = vec![edit, fin("x"), say("it failed")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    unpinned(&ask, "t", &["build/d/t.sh"]);
    std::fs::remove_dir_all(&dir).expect("remove");
    let linked = std::os::windows::fs::symlink_dir(FAR, &dir).is_ok();
    if !linked {
        g.w.root.junction(&dir.to_string_lossy(), FAR);
    }
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    lifted_nothing(&answer_to(&g, &chat, &ask));
    could_not_start(&g, &chat, "t");

    let replies = vec![fin("again"), say("it failed")];
    let (more, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    ev.extend(more);
    let shown: &[&str] = if linked { &["./build/d/t.sh"] } else { &[] };
    unpinned(&ask, "t", shown);
    std::fs::remove_dir(&dir).expect("the link");
    real();
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    lifted_nothing(&answer_to(&g, &chat, &ask));
    could_not_start(&g, &chat, "t");
    assert_eq!(g.logged(&chat).len(), 2);
    g.audit_asked(&chat, &ev);
}

/// T-O3-99 (U2, U3, U4): a check the engine fails on asks in Auto with no reason or script and pins nothing; once the engine answers again, the target changed. Outside Auto it asks only when the task holds a denial.
#[tokio::test]
async fn t99_the_engine_fails() {
    let g = G::new("t99");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    let check = ck("t", "true");
    let command = check.command.clone();
    g.auto.fail_on(Some(&command));
    let config = cfg(vec![check, fail("f")], vec![]);
    g.set(&mut c, &chat, &allowing(10, config.clone())).await;
    let edit = calls(&[ed("src/a.txt", "a2", "A2")]);
    let replies = vec![edit, fin("x"), say("it failed")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    let no_reason = |ask: &Value| {
        assert_eq!(ask["stop"]["kind"], "structural", "{ask}");
        assert_eq!(ask["reasons"], json!([]), "{ask}");
        assert_eq!(ask.get("scripts"), None, "{ask}");
    };
    no_reason(&ask);
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(g.outcomes(&chat)[0], ("t".to_owned(), "passed".to_owned()));
    assert_eq!(pins(&answer_to(&g, &chat, &ask)), Vec::<String>::new());

    let replies = || vec![fin("again"), say("it failed")];
    let (more, ask) = to_gate(&g, &mut c, &chat, replies(), "deny").await;
    ev.extend(more);
    no_reason(&ask);
    g.auto.fail_on(None);
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    lifted_nothing(&answer_to(&g, &chat, &ask));
    could_not_start(&g, &chat, "t");

    g.auto.fail_on(Some(&command));
    g.mode(&mut c, &chat, "ask").await;
    let before = asks(&g, &chat).len();
    ev.extend(g.retry(&mut c, &chat, &config, true).await);
    assert_eq!(asks(&g, &chat).len(), before, "no denial in the task");
    let denied = vec![calls(&[sh("echo no")]), fin("last")];
    let (more, ask) = to_gate(&g, &mut c, &chat, denied, "deny").await;
    ev.extend(more);
    no_reason(&ask);
    say_to(&mut c, &chat, &ask, "deny").await;
    let ran = g.logged(&chat).len();
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(g.finished(&chat).len(), 4);
    let last = g.finished(&chat).pop().expect("an end");
    assert_eq!(last["layers"][0]["reason"], "denied", "{last}");
    let after: Vec<_> = g.outcomes(&chat).split_off(ran);
    assert!(after.iter().all(|(_, o)| o != "passed"), "{after:?}");
    g.audit_asked(&chat, &ev);
}

/// T-O3-14, 20 (C3, C9, Z7): a folder that is a link stops the check before its script is looked at; a switch to Auto during a check asks from the next one.
#[tokio::test]
async fn t14_folder_first_and_t20_switch_to_auto() {
    let g = G::new("t14a");
    commit(&g, &[("scripts/x.sh", script(&g, "x"))]);
    set_ok(&g);
    g.release("x");
    let mut c = g.d.client().await;
    let chat = auto_chat(&g, &mut c).await;
    junction(&chat.clone.join("build"), &chat.clone.join("scripts"));
    let linked = in_folder(ck("j", "./x.sh"), "build");
    g.set(&mut c, &chat, &cfg(vec![linked], vec![])).await;
    let replies = vec![changes("scripts/x.sh"), fin("x"), say("it failed")];
    g.begin(&mut c, &chat, replies).await;
    let mut ev = g.rest(&mut c, &chat).await;
    could_not_start(&g, &chat, "j");
    assert_eq!((asks(&g, &chat).len(), g.auto.opened()), (0, 0));
    std::fs::remove_dir(chat.clone.join("build")).expect("the link");

    g.mode(&mut c, &chat, "ask").await;
    let script = |name: &str| ck(name, "./scripts/x.sh");
    let tests = vec![script("one"), g.wait("w"), script("two")];
    g.set(&mut c, &chat, &cfg(tests, vec![])).await;
    g.begin(&mut c, &chat, vec![fin("again")]).await;
    ev.extend(g.started(&mut c, &chat, "w").await);
    let so_far = (runs(&g, "x"), asks(&g, &chat).len());
    assert_eq!(so_far, (1, 0), "Ask has no U2");
    g.mode(&mut c, &chat, "auto").await;
    g.release("w");
    let (more, ask) = gate_ask(&mut c, &chat, "deny").await;
    ev.extend(more);
    unpinned(&ask, "two", &["scripts/x.sh"]);
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(runs(&g, "x"), 2);
    assert_eq!(g.finished(&chat)[1]["result"], "passed");
    g.audit_asked(&chat, &ev);
}

const LOGIN_OFF: &str =
    "GIT_CONFIG_COUNT=1\nGIT_CONFIG_KEY_0=credential.helper\nGIT_CONFIG_VALUE_0=\n";

fn print_env(g: &G, name: &str) -> String {
    format!(
        "env | grep -e ^GIT_CONFIG_COUNT -e ^GIT_CONFIG_KEY -e ^GIT_CONFIG_VALUE | sort > {}",
        g.at(name)
    )
}

/// T-O3-73 (U5, A3 G1, G2): a check in Auto, and one allowed at a prompt raised there, gets git's login off; one in Ask doesn't.
#[tokio::test]
async fn t73_the_auto_environment() {
    let g = G::new("t73");
    let body = format!("#!/bin/sh\n# v1\n{}\n", print_env(&g, "s"));
    commit(&g, &[("scripts/test.sh", body)]);
    let mut c = g.d.client().await;
    for (mode, want) in [("auto", LOGIN_OFF), ("ask", "")] {
        let chat = g.chat(&mut c).await;
        g.mode(&mut c, &chat, mode).await;
        let check = ck(mode, &print_env(&g, mode));
        g.set(&mut c, &chat, &cfg(vec![check], vec![])).await;
        let ev = g.task(&mut c, &chat, []).await;
        assert_eq!(g.marked_text(mode), want, "{mode}");
        g.audit(&chat, &ev);
    }
    let chat = auto_chat(&g, &mut c).await;
    let after = ck("after", &print_env(&g, "after"));
    let tests = vec![ck("t", "./scripts/test.sh"), after];
    g.set(&mut c, &chat, &cfg(tests, vec![])).await;
    let replies = vec![changes("scripts/test.sh"), fin("x")];
    let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
    g.mode(&mut c, &chat, "ask").await;
    say_to(&mut c, &chat, &ask, "allowOnce").await;
    ev.extend(g.rest(&mut c, &chat).await);
    assert_eq!(g.marked_text("s"), LOGIN_OFF, "raised in Auto");
    assert!(g.marked("after"));
    assert_eq!(g.marked_text("after"), "", "started in Ask");
    g.audit_asked(&chat, &ev);
}

/// T-O3-74 (U1, U2, U3, U5, A3 D1, AGY-O3-P1, O3-A18): an elevated daemon alone keeps the unknown-script stop; with any other cause only the task's own denial asks; git's login is off in each.
#[tokio::test]
async fn t74_degraded_auto() {
    for (row, elevated, powershell, raised) in [
        ("a", true, false, false),
        ("b", true, true, false),
        ("c", false, true, false),
        ("d", false, false, true),
        ("d2", true, false, true),
    ] {
        let mut g = G::new(&format!("t74{row}"));
        let (file, text) = if powershell {
            ("scripts/test.ps1", "# v1\n")
        } else {
            ("scripts/test.sh", "#!/bin/sh\n# v1\ntrue\n")
        };
        commit(&g, &[(file, text.to_owned())]);
        let mut c = g.d.client().await;
        let chat = auto_chat(&g, &mut c).await;
        drop(c);
        g.auto.elevated = elevated;
        g.auto.notice = raised.then_some(AUTO_NOTICE_VERSION + 1);
        g.opts.shell = powershell.then(crate::h24::powershell_shell);
        let g = g.restart(|_| {}).await;
        let mut c = g.d.client().await;
        let causes: Vec<&str> = [
            elevated.then_some("elevated"),
            powershell.then_some("powershellOnly"),
            raised.then_some("noticeChanged"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let listed = info(&mut c, &chat.id).await;
        let got = listed["autoDegraded"].as_array().expect("causes");
        assert_eq!(got.len(), causes.len(), "{row}: {listed}");
        assert!(causes.iter().all(|c| got.contains(&json!(c))), "{row}");

        let env = if powershell {
            let out = g.mark("env").display().to_string();
            let value = "\"$env:GIT_CONFIG_COUNT $env:GIT_CONFIG_KEY_0\"";
            format!("Set-Content -LiteralPath '{out}' -Value {value}")
        } else {
            let value = "\"$GIT_CONFIG_COUNT $GIT_CONFIG_KEY_0\"";
            format!("echo {value} > {}", g.at("env"))
        };
        let run = ck("t", &format!("./{file}"));
        let tests = vec![plain("k", "echo k"), ck("env", &env), run, fail("f")];
        let config = cfg(tests, vec![]);
        g.set(&mut c, &chat, &config).await;
        let denied = calls(&[sh("echo k")]);
        let replies = vec![changes(file), denied, fin("x"), say("it failed")];
        let (mut ev, ask) = to_gate(&g, &mut c, &chat, replies, "deny").await;
        assert_eq!(ask["stop"]["kind"], "deniedInTask", "{row}: {ask}");
        assert_eq!(ask["gateCheck"]["name"], "k", "{row}");
        say_to(&mut c, &chat, &ask, "allowOnce").await;
        ev.extend(g.rest(&mut c, &chat).await);
        assert_eq!(g.marked_text("env").trim(), "1 credential.helper", "{row}");
        let asked = asks(&g, &chat);
        if row == "a" {
            assert_eq!(asked.len(), 2, "{row}: {asked:#?}");
            unpinned(&asked[1], "t", &[file]);
            assert_eq!(pins(&answer_to(&g, &chat, &asked[1])), [file]);
            ev.extend(g.retry(&mut c, &chat, &config, true).await);
            assert_eq!(asks(&g, &chat).len(), 2, "{row}: pinned and lifted");
            let other = auto_chat(&g, &mut c).await;
            let ev = g.task(&mut c, &other, [say("it failed")]).await;
            assert_eq!(asks(&g, &other).len(), 0, "unchanged");
            g.audit(&other, &ev);
        } else {
            assert_eq!(asked.len(), 1, "{row}: {asked:#?}");
        }
        assert_eq!(g.auto.fj.calls(), 0, "{row}");
        g.audit_asked(&chat, &ev);
    }
}
