//! When a program starts, how it is found and what it is given: T-MCP2-01 to 07, 14, 15, 37, 41 and 50.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde_json::json;
use sha2::{Digest as _, Sha256};
use svapna_mcp::{CallFailure, Fault, Shown, StartFiles};
use svapna_protocol::ToolServerFaultKind as Kind;
use svapna_provider::KeyStoreError;

use crate::h::*;
use crate::h1::{KEY, KEY2, hidden, pa, plain, program};
use crate::ks::Op;

/// T-MCP2-01: a new server, its state and a refresh start nothing.
#[tokio::test]
async fn t01_nothing_starts_before_it_is_needed() {
    let w = World::new("t01");
    let chat = w.chat("ch1", &json!({}));
    let id = w.add(&fp("Tickets"));
    w.con.list_changed().await;
    assert_eq!(w.state(&id), None, "nothing was read");
    let refused = w.con.refresh(&pa(), &id).await;
    assert_eq!(refused, Err(Fault::NeedsOwnCopy), "only a chat starts one");
    assert_eq!(w.state(&id), None);
    assert_eq!(chat.runs().len(), 0);
    w.assert_nothing_runs("before the first use");
    let used = w.call(&chat, &id, json!({ "number": 7 })).await;
    assert_eq!(text(used), "issue 7");
    let _ = chat.one_run();
}

/// T-MCP2-02: the first lookup starts the program, a second chat's answers from the saved list, and only `prepare` starts one there.
#[tokio::test]
async fn t02_the_first_lookup() {
    let w = World::new("t02");
    let (one, two) = (w.chat("ch1", &json!({})), w.chat("ch2", &json!({})));
    let id = w.add(&fp("Tickets"));
    let names = ["read_issue", "post_comment", "delete_repo"];
    assert_eq!(w.names(&one, &id).await.expect("a list"), names);
    assert_eq!(one.one_run().args, Vec::<String>::new());
    assert_eq!(one.heard("tools/list"), 1);

    let who = two.who("task-1");
    let found = w.con.tools(&who, &id).await.expect("a list");
    assert_eq!(found.server, "Tickets");
    assert_eq!(found.fingerprint, w.fingerprint(&id));
    assert_eq!(found.list.tools.len(), 3);
    assert_eq!(two.runs().len(), 0, "the saved list is enough");

    let shown = Shown {
        fingerprint: found.fingerprint.clone(),
        tool: "read_issue".to_owned(),
        version: found.list.tools[0].version.clone(),
    };
    let ready = w.con.prepare(&who, &id, &shown).await.expect("ready");
    assert_eq!((two.heard("tools/list"), two.sent()), (1, 0));
    let sent = ready.send(object(json!({ "number": 1 }))).await;
    assert_eq!(text(sent), "issue 1");
    let _ = two.one_run();
    assert_eq!((two.heard("tools/list"), two.sent()), (1, 1));
}

fn same_path(a: &Path, b: &Path) -> bool {
    std::fs::canonicalize(a).expect("a path") == std::fs::canonicalize(b).expect("a path")
}

/// T-MCP2-03: every chat has a process of its own in its own folder, and the end of one leaves the other's call alone.
#[tokio::test]
async fn t03_each_chat_has_its_own() {
    let w = World::new("t03");
    let plan = json!({ "made": true });
    let (one, two) = (w.chat("ch1", &plan), w.chat("ch2", &plan));
    let id = w.add(&fp("Tickets"));
    let _ = text(w.call(&one, &id, json!({ "number": 1 })).await);
    let running = w.call(&two, &id, json!({ "number": 2, "do": "sleep", "ms": 6000 }));
    let ending = async {
        until("the call reached FP", LONG, || two.sent() == 1).await;
        w.con.end_chat(&one.id).await;
        assert!(!w.is_alive(one.one_run().pid), "its own program is gone");
        assert!(w.is_alive(two.one_run().pid), "the other's runs on");
    };
    let (answer, ()) = tokio::join!(running, ending);
    assert_eq!(text(answer), "issue 2");
    for chat in [&one, &two] {
        let run = chat.one_run();
        assert!(same_path(&run.cwd, &chat.place.folder), "{:?}", run.cwd);
        let made = std::fs::read_to_string(chat.place.folder.join("made.txt"));
        assert_eq!(made.expect("made.txt"), run.pid.to_string());
    }
}

/// The 13 of the first trial of the library, and two more.
fn odd_arguments() -> Vec<String> {
    [
        "a b",
        "",
        "\"",
        "\\\"",
        "C:\\x\\",
        "%PATH%",
        "!x!",
        "^",
        "a&echo PWNED>pwned.txt",
        "a|b",
        "(x)",
        "é 日本",
        "a\"&b%c",
        "--flag=\"a b\"",
        "last one\\",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// T-MCP2-04: every argument arrives as it was entered, through an `.exe` and a `.cmd`, in a folder with a space.
#[tokio::test]
async fn t04_arguments_arrive_exactly() {
    let w = World::new("t04");
    let odd = w.root.dir("a folder é (1) & more");
    let exe = odd.join("tool.exe");
    std::fs::copy(fp_exe(), &exe).expect("copy FP");
    let cmd = odd.join("tool.cmd");
    std::fs::write(&cmd, "@\"%~dp0tool.exe\" %*\r\n").expect("the starter");
    let all = odd_arguments();
    for (name, path) in [("exe", &exe), ("cmd", &cmd)] {
        let chat = w.chat(name, &json!({}));
        // Every second one is kept as a secret, which must make no difference.
        let args = all.iter().enumerate().map(|(i, arg)| {
            if i % 2 == 0 || arg.is_empty() {
                plain(arg)
            } else {
                hidden(arg)
            }
        });
        let command = path.display().to_string();
        let id = w.add(&program(name, &command, args.collect(), &[]));
        let _ = text(w.call(&chat, &id, json!({ "number": 1 })).await);
        assert_eq!(chat.one_run().args, all, "{name}");
        assert!(!chat.place.folder.join("pwned.txt").exists(), "{name}");
        assert!(!odd.join("pwned.txt").exists(), "{name}");
    }
}

/// T-MCP2-04: a script whose path cmd.exe would read otherwise is not started.
#[tokio::test]
async fn t04_an_unsafe_script_path() {
    let w = World::new("t04b");
    let chat = w.chat("ch1", &json!({}));
    let cmd = w.root.dir("100%PATH%").join("tool.cmd");
    std::fs::write(&cmd, starter("")).expect("the starter");
    let command = cmd.display().to_string();
    let id = w.add(&program("Odd", &command, Vec::new(), &[]));
    let refused = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(refused, (Kind::UnsafeArgument, false));
    assert_eq!(chat.runs().len(), 0);
}

/// Puts batch files in the chat's own copy that write the marker given back when they run.
fn plant(chat: &Chat, names: &[&str]) -> PathBuf {
    let marker = chat.reports.join("planted-ran.txt");
    for name in names {
        chat.put(name, &format!("@echo ran>\"{}\"\r\n", marker.display()));
    }
    marker
}

fn plant_exe(chat: &Chat, name: &str) {
    std::fs::copy(fp_exe(), chat.place.folder.join(name)).expect("a plant");
}

/// T-MCP2-05: a program of the same name in the start folder is never the one that runs.
#[tokio::test]
async fn t05_a_repo_cannot_put_its_own_in_the_way() {
    let w = World::new("t05");
    let bin = w.root.dir("bin");
    std::fs::write(bin.join("fake-tool.cmd"), starter("from-path")).expect("the starter");
    let bin = bin.display().to_string();
    let rows = [
        ("fake-tool", ""),
        ("fake-tool", "."),
        ("fake-tool.cmd", ".\\"),
    ];
    for (n, (command, first)) in rows.into_iter().enumerate() {
        let row = format!("{command} after {first:?} in PATH");
        let mut chat = w.chat(&format!("ch{n}"), &json!({}));
        let marker = plant(&chat, &["fake-tool.cmd", "fake-tool.bat"]);
        plant_exe(&chat, "fake-tool.exe");
        plant_exe(&chat, "node.exe");
        chat.path_first(&[first, &bin]);
        let id = w.add(&program(&format!("Row {n}"), command, Vec::new(), &[]));
        let _ = text(w.call(&chat, &id, json!({ "number": 1 })).await);
        let run = chat.one_run();
        assert_eq!(run.args, ["from-path"], "{row}");
        assert!(!marker.exists(), "{row}");
        let path = run.env.iter().find(|(k, _)| k.eq_ignore_ascii_case("path"));
        let path = path.and_then(|(_, v)| v.as_str()).expect("a PATH");
        for part in std::env::split_paths(path) {
            assert!(part.is_absolute(), "{row}: {part:?} is still in PATH");
        }

        let mut without = w.chat(&format!("no{n}"), &json!({}));
        let marker = plant(&without, &["fake-tool.cmd", "fake-tool.bat"]);
        plant_exe(&without, "fake-tool.exe");
        without.path_first(&[first]);
        let gone = failed(w.call(&without, &id, json!({})).await);
        assert_eq!(gone, (Kind::NotInstalled, false), "{row}");
        assert_eq!(without.runs().len(), 0, "{row}");
        assert!(!marker.exists(), "{row}");
    }
}

/// The variables of a run by upper-case name, without what Windows keeps for itself.
fn variables(run: &Run) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = run
        .env
        .iter()
        .filter(|(name, _)| !name.starts_with('='))
        .map(|(name, value)| {
            let value = value.as_str().expect("a text").to_owned();
            (name.to_uppercase(), value)
        })
        .collect();
    all.sort();
    all
}

fn names_of(all: &[(String, String)]) -> Vec<&str> {
    all.iter().map(|(name, _)| name.as_str()).collect()
}

/// T-MCP2-06: a program gets the chat's environment and its own values, and nothing more.
#[tokio::test]
async fn t06_the_environment() {
    let w = World::new("t06");
    let chat = w.chat("ch1", &json!({}));
    let exe = fp_exe().display().to_string();
    let own = [("API_BASE", "x"), ("my_var", "mine"), ("TOKEN", KEY)];
    let id = w.add(&program("Tickets", &exe, Vec::new(), &own));
    let _ = w.add(&program("Other", &exe, Vec::new(), &[("OTHER", KEY2)]));
    let _ = text(w.call(&chat, &id, json!({ "number": 1 })).await);
    let lossy = |part: &OsStr| part.to_string_lossy().into_owned();
    let mut want: Vec<(String, String)> = chat
        .place
        .env
        .iter()
        .map(|(name, value)| (lossy(name).to_uppercase(), lossy(value)))
        .filter(|(name, _)| name != "MY_VAR")
        .collect();
    let added = [
        ("API_BASE", "x"),
        ("MY_VAR", "mine"),
        ("NODEFAULTCURRENTDIRECTORYINEXEPATH", "1"),
        ("TOKEN", KEY),
    ];
    want.extend(added.map(|(name, value)| (name.to_owned(), value.to_owned())));
    want.sort();
    let got = variables(&chat.one_run());
    assert_eq!(names_of(&got), names_of(&want));
    assert!(got == want, "a value differs");
    w.swept(KEY, &[]);
}

/// T-MCP2-06: without its kept values a program isn't started.
#[tokio::test]
async fn t06_no_start_without_its_values() {
    let w = World::new("t06b");
    let chat = w.chat("ch1", &json!({}));
    let exe = fp_exe().display().to_string();
    let id = w.add(&program("Tickets", &exe, Vec::new(), &[("TOKEN", KEY)]));
    w.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
    let locked = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(locked, (Kind::KeyUnavailable, false));
    w.ks.heal();
    for name in w.ks.names() {
        w.ks.tamper(&name, None);
    }
    let gone = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(gone, (Kind::EnterKeyAgain, false));
    assert_eq!(chat.runs().len(), 0);
}

/// T-MCP2-07: a program and the children of its first line are in the agent job.
#[tokio::test]
async fn t07_in_the_agent_job() {
    let w = World::new("t07");
    let chat = w.chat("ch1", &json!({ "children": true }));
    let id = w.add(&fp("Tickets"));
    let _ = text(w.call(&chat, &id, json!({ "number": 1 })).await);
    let run = chat.one_run();
    assert!(run.children.len() >= 3, "{run:?}");
    for pid in run.children.iter().chain([&run.pid]) {
        assert!(w.is_alive(*pid), "{pid} is outside the agent job");
    }
}

/// T-MCP2-14: without a copy of its own a chat starts nothing, whether svapna knows the tools or not.
#[tokio::test]
async fn t14_no_own_copy() {
    let w = World::new("t14");
    let (one, two) = (w.chat("ch1", &json!({})), w.chat("ch2", &json!({})));
    let id = w.add(&fp("Tickets"));
    let who = two.who_without_a_copy();
    for saved in [false, true] {
        let found = w.names_as(&who, &id).await;
        assert_eq!(found, Err(Fault::NeedsOwnCopy), "saved: {saved}");
        let called = w.call_as(&who, &id, "read_issue", json!({})).await;
        assert_eq!(called, Err(CallFailure::unsent(Fault::NeedsOwnCopy)));
        let shown = w.card(&one.who("task-1"), &id, "read_issue").await;
        let shown = shown.expect("a card");
        let ready = w.con.prepare(&who, &id, &shown).await;
        assert_eq!(ready.expect_err("no copy"), Fault::NeedsOwnCopy);
        assert_eq!(two.runs().len(), 0);
    }
    let sentence = Fault::NeedsOwnCopy.sentence("Tickets");
    assert!(sentence.contains("Tickets") && sentence.contains("own copy"));
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest
        .iter()
        .fold(String::new(), |hex, b| hex + &format!("{b:02x}"))
}

/// T-MCP2-15: the gate gets every file of the chat's copy that the command names, with the hash of its content.
#[tokio::test]
async fn t15_the_files_the_gate_is_asked_about() {
    let w = World::new("t15");
    let mut chat = w.chat("ch1", &json!({}));
    chat.place.folder = w.root.dir("ch1/copy/app");
    let server = chat.put("tools/server.js", "// the server");
    let config = chat.put("tools/x.json", "{ \"a\": 1 }");
    let start = chat.put("tools/start.cmd", &starter(""));
    let top = chat.place.copy.join("top.txt");
    std::fs::write(&top, "above the start folder").expect("a file");
    let outside = w.root.path.join("ch1").join("outside.txt");
    std::fs::write(&outside, "outside").expect("a file");

    let exe = fp_exe().display().to_string();
    let full = |path: &Path| path.display().to_string();
    let (server_path, outside, start_path) = (full(&server), full(&outside), full(&start));
    let rows: [(&str, &str, &[&str], &[&Path]); 9] = [
        ("a relative path", &exe, &["tools/server.js"], &[&server]),
        ("after the =", &exe, &["--config=tools/x.json"], &[&config]),
        ("after a second =", &exe, &["--a=b=tools/x.json"], &[]),
        ("the command itself", &start_path, &[], &[&start]),
        ("a full path", &exe, &[&server_path], &[&server]),
        ("above the start folder", &exe, &["../top.txt"], &[&top]),
        (
            "outside the copy",
            &exe,
            &["../../outside.txt", &outside],
            &[],
        ),
        (
            "a folder and nothing",
            &exe,
            &["tools", "tools/none.js"],
            &[],
        ),
        (
            "two, one of them twice",
            &exe,
            &["tools/x.json", "TOOLS\\server.js", "--c=tools/x.json"],
            &[&config, &server],
        ),
    ];
    for (row, command, args, want) in rows {
        let args = args.iter().map(|arg| plain(arg)).collect();
        let id = w.add(&program(row, command, args, &[]));
        let _ = w.names(&chat, &id).await.expect(row);
        let mut got: Vec<(String, String)> = chat
            .asked()
            .concat()
            .iter()
            .map(|file| (full(&file.path).to_lowercase(), file.sha256.clone()))
            .collect();
        let mut want: Vec<(String, String)> = want
            .iter()
            .map(|path| {
                let bytes = std::fs::read(path).expect("a file");
                let path = full(path).to_lowercase().replace('/', "\\");
                (path, sha256(&bytes))
            })
            .collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "{row}");
    }
}

/// T-MCP2-15: the gate is asked before every start with the content of that moment, and its no starts nothing.
#[tokio::test]
async fn t15_the_gate_decides() {
    let w = World::new("t15b");
    let mut chat = w.chat("ch1", &json!({}));
    chat.put("tools/server.js", "one");
    let exe = fp_exe().display().to_string();
    let args = vec![plain("tools/server.js")];
    let id = w.add(&program("Tickets", &exe, args, &[]));

    chat.answer_the_gate(Err(Fault::NotAllowed));
    let looked = w.names(&chat, &id).await;
    assert_eq!(looked, Err(Fault::NotAllowed), "a lookup");
    let called = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(called, (Kind::NotAllowed, false));
    assert_eq!(chat.asked().len(), 2);
    assert_eq!(chat.runs().len(), 0, "a no starts nothing");
    w.assert_nothing_runs("after a no");

    chat.answer_the_gate(Ok(StartFiles::Same));
    for _ in 0..2 {
        let _ = text(w.call(&chat, &id, json!({})).await);
    }
    let asked = chat.asked();
    assert_eq!(asked.len(), 1, "once for each start: {asked:?}");
    assert_eq!(asked[0][0].sha256, sha256(b"one"));
    w.con.end_chat(&chat.id).await;
    chat.put("tools/server.js", "two");
    let _ = text(w.call(&chat, &id, json!({})).await);
    let asked = chat.asked();
    assert_eq!(asked[0][0].sha256, sha256(b"two"), "the content now");
    assert_eq!(chat.runs().len(), 2);
}

/// T-MCP2-37: a `.cmd` that starts `helper` by its bare name doesn't get the one that lies in the repo.
#[tokio::test]
async fn t37_a_batch_file_does_not_look_in_the_start_folder() {
    let w = World::new("t37");
    let bin = w.root.dir("bin");
    std::fs::write(bin.join("npy.cmd"), "@helper from-npy %*\r\n").expect("the starter");
    std::fs::write(bin.join("helper.cmd"), starter("from-path")).expect("the helper");
    let name = "nodefaultcurrentdirectoryinexepath";
    let own = [(name, "0")];
    let rows: [(&str, &[(&str, &str)]); 2] = [("as usual", &[]), ("its own value", &own)];
    for (n, (row, own)) in rows.into_iter().enumerate() {
        let mut chat = w.chat(&format!("ch{n}"), &json!({}));
        chat.place.env.push((name.into(), "2".into()));
        let marker = plant(&chat, &["helper.cmd", "helper.bat"]);
        plant_exe(&chat, "helper.exe");
        chat.path_first(&[&bin.display().to_string()]);
        let id = w.add(&program(row, "npy", Vec::new(), own));
        let _ = text(w.call(&chat, &id, json!({})).await);
        let run = chat.one_run();
        assert_eq!(run.args, ["from-path", "from-npy"], "{row}");
        assert!(!marker.exists(), "{row}");
        let set: Vec<_> = run
            .env
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
            .collect();
        assert_eq!(set, ["1"], "{row}");
    }
}

fn put_program(dir: &Path, name: &str) {
    let ending = Path::new(name).extension().unwrap_or_default();
    if ending == "exe" || ending == "com" {
        std::fs::copy(fp_exe(), dir.join(name)).expect("copy FP");
    } else {
        std::fs::write(dir.join(name), starter(name)).expect("a starter");
    }
}

/// T-MCP2-41: the first folder of PATH wins, then the endings in their order, and what is no program isn't found.
#[tokio::test]
async fn t41_how_a_command_is_found() {
    let w = World::new("t41");
    let (one, two) = (w.root.dir("one"), w.root.dir("two"));
    let in_one = [
        "both.cmd",
        "all.bat",
        "all.cmd",
        "all.com",
        "all.exe",
        "late.bat",
        "late.cmd",
        "typed.cmd",
        "typed.cmd.exe",
        "bare",
    ];
    for name in in_one {
        put_program(&one, name);
    }
    std::fs::create_dir_all(one.join("folder.exe")).expect("a folder");
    for name in ["both.exe", "folder.cmd", "dotted.v2.cmd"] {
        put_program(&two, name);
    }
    let missing = w.root.path.join("missing").display().to_string();
    let quoted = format!("\"{}\"", one.display());
    let second = two.display().to_string();
    let path = [missing.as_str(), "relative", "", &quoted, &second];
    let full = two.join("both").display().to_string();
    let rows = [
        ("both", Some("both.cmd")),
        ("all", Some("all.exe")),
        ("late", Some("late.cmd")),
        ("typed.cmd", Some("typed.cmd")),
        ("ALL.BAT", Some("all.bat")),
        ("dotted.v2", Some("dotted.v2.cmd")),
        ("folder", Some("folder.cmd")),
        (full.as_str(), Some("both.exe")),
        ("bare", None),
        ("nowhere", None),
    ];
    for (n, (command, want)) in rows.into_iter().enumerate() {
        let mut chat = w.chat(&format!("ch{n}"), &json!({}));
        chat.put("relative/nowhere.cmd", &starter("relative"));
        chat.path_first(&path);
        let id = w.add(&program(&format!("Row {n}"), command, Vec::new(), &[]));
        let outcome = w.call(&chat, &id, json!({ "number": 1 })).await;
        let Some(want) = want else {
            let not = Fault::NotInstalled {
                command: command.to_owned(),
            };
            assert_eq!(outcome, Err(CallFailure::unsent(not)), "{command}");
            assert_eq!(chat.runs().len(), 0, "{command}");
            continue;
        };
        let _ = text(outcome);
        let run = chat.one_run();
        let ran = run.args.first().cloned().unwrap_or_else(|| {
            let name = run.exe.file_name().expect("a name");
            name.to_string_lossy().into_owned()
        });
        assert_eq!(ran, want, "{command}");
    }
}

/// T-MCP2-41: the server's own `PATH`, in any letters' case, wins over the chat's.
#[tokio::test]
async fn t41_the_servers_own_path_wins() {
    let w = World::new("t41b");
    let (chats, own) = (w.root.dir("chats"), w.root.dir("own"));
    std::fs::write(chats.join("tool.cmd"), starter("chats")).expect("a starter");
    std::fs::write(own.join("tool.cmd"), starter("own")).expect("a starter");
    let mut chat = w.chat("ch1", &json!({}));
    chat.path_first(&[&chats.display().to_string()]);
    let own = own.display().to_string();
    let id = w.add(&program("Tickets", "tool", Vec::new(), &[("pAtH", &own)]));
    let _ = text(w.call(&chat, &id, json!({})).await);
    assert_eq!(chat.one_run().args, ["own"]);
}

/// T-MCP2-50: two calls at the same moment start one program and read its list once.
#[tokio::test]
async fn t50_two_uses_at_once() {
    let w = World::new("t50");
    let chat = w.chat("ch1", &json!({ "readyMs": 500 }));
    let id = w.add(&fp("Tickets"));
    let (one, two) = tokio::join!(
        w.call(&chat, &id, json!({ "number": 1 })),
        w.call(&chat, &id, json!({ "number": 2 }))
    );
    assert_eq!(text(one), "issue 1");
    assert_eq!(text(two), "issue 2");
    let _ = chat.one_run();
    assert_eq!(chat.heard("tools/list"), 1);
}
