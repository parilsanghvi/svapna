//! Real kills of a daemon in a process of its own, then a daemon in this process on the same home: T-A3-66, 80, 81, 82.

use std::io::BufRead as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_judge::DenialBy;
use svapna_winsys::command::{JobChild, JobCommand, Stdio};
use svapna_winsys::job::{KillOnCloseJob, spawn_in_job};

use crate::h::*;
use crate::j_judge::{AGENT, DECISIONS, NOT_SURE, STRONG, SURE, decision, models, stream, strong};

/// The kill tests run one after another.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const LIMIT: Duration = Duration::from_secs(30);

fn stand_in_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in exe.ancestors().skip(1).take(3) {
        find(root, 2, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
        .expect("no crash_stand_in: run `cargo test -p svapna-daemon --test crash_stand_in` first")
}

fn find(dir: &Path, depth: u32, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if depth > 0 {
                find(&p, depth - 1, best);
            }
        } else if name.starts_with("crash_stand_in-")
            && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && let Ok(m) = e.metadata().and_then(|m| m.modified())
            && best.as_ref().is_none_or(|(t, _)| m > *t)
        {
            *best = Some((m, p));
        }
    }
}

/// Waits until `f` gives something, at most 30 seconds.
async fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + LIMIT;
    loop {
        if let Some(t) = f() {
            return t;
        }
        assert!(Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A chat's whole stored records, while another process may be writing the next one.
fn records(home: &Path, chat: &str) -> Vec<Value> {
    let file = home.join("chats").join(chat).join("messages.jsonl");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let whole = text.rfind('\n').map_or("", |end| &text[..end]);
    whole
        .lines()
        .map(|l| serde_json::from_str(l).expect("a record"))
        .collect()
}

fn of(records: &[Value], kind: &str) -> Vec<Value> {
    records
        .iter()
        .filter(|r| r["type"] == kind)
        .cloned()
        .collect()
}

/// A prompt no record has ended yet.
fn open_prompt(records: &[Value]) -> Option<Value> {
    let ended = |ask: &Value| {
        records.iter().any(|r| {
            (r["type"] == "permissionAnswered" || r["type"] == "permissionCancelled")
                && r["askId"] == ask["askId"]
        })
    };
    of(records, "permissionAsked")
        .into_iter()
        .find(|p| !ended(p))
}

/// Answers each prompt as it is stored, until `end` is true.
async fn answering(
    home: &Path,
    c: &mut Client,
    chat: &str,
    f: impl Fn(&Value) -> &'static str,
    end: impl Fn(&[Value]) -> bool,
) {
    let mut deadline = Instant::now() + LIMIT;
    loop {
        let now = records(home, chat);
        if let Some(p) = open_prompt(&now) {
            answered(c, chat, &p, f(&p)).await;
            deadline = Instant::now() + LIMIT;
            continue;
        }
        if end(&now) {
            return;
        }
        assert!(Instant::now() < deadline, "the run hangs: {now:#?}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// One reply of the stand-in's script, for a request to `path` only.
fn reply(path: &str, r: &Reply) -> Value {
    let steps: Vec<Value> = r
        .steps
        .iter()
        .map(|s| match s {
            crate::support::Step::Chunk(b) => json!({ "chunk": String::from_utf8_lossy(b) }),
            _ => panic!("only chunks"),
        })
        .collect();
    json!({ "path": path, "status": r.status, "steps": steps })
}

fn agent(command: &str) -> Value {
    reply(&stream(AGENT), &rs(command))
}

fn light(ordinary: f64) -> Value {
    reply(DECISIONS, &decision(ordinary, 100))
}

fn strongly(answer: &str) -> Value {
    reply(&stream(STRONG), &strong(answer, Some((100, 0, 4))))
}

/// The stand-in daemon on `home`, in a job that ends whatever it started once this is dropped.
struct Proc {
    child: JobChild,
    lines: Receiver<String>,
    home: PathBuf,
    _job: KillOnCloseJob,
    _exe: Root,
}

impl Proc {
    /// Starts it with a script, stopping at the record `at` names (`before <type>` or `after <type>`).
    fn start(w: &World, home: &Root, script: &[Value], at: Option<&str>) -> Self {
        let exe = Root::new("a3-kill-exe");
        let program = exe.path.join("svapna-daemon.exe");
        std::fs::copy(stand_in_exe(), &program).expect("copy the stand-in");
        let home = home.path.clone();
        std::fs::write(home.join("standin-script.json"), json!(script).to_string())
            .expect("script");
        std::fs::write(home.join("config.toml"), models()).expect("config");
        let _ = std::fs::remove_file(home.join("daemon").join("token"));
        let _ = std::fs::remove_file(home.join("standin-requests.log"));
        let mut command = JobCommand::new(&program);
        command
            .env("SVAPNA_HOME", &home)
            .env("SVAPNA_TEST_CLONES", &w.svwt)
            .env("SVAPNA_TEST_DAEMON_ROLE", "scripted")
            .env_remove("SVAPNA_TEST_KEY")
            .env_remove("SVAPNA_TEST_LIVE")
            .env_remove("SVAPNA_TEST_RESULT")
            .env_remove("SVAPNA_TEST_STOP_AT")
            .stdout(Stdio::Piped);
        if let Some(at) = at {
            command.env("SVAPNA_TEST_STOP_AT", at);
        }
        let (mut child, job) = spawn_in_job(&command).expect("start the stand-in");
        let out = child.stdout.take().expect("its output");
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
        Self {
            child,
            lines,
            home,
            _job: job,
            _exe: exe,
        }
    }

    /// A connection that completed the handshake.
    async fn client(&self) -> Client {
        let file = self.home.join("daemon").join("token");
        let token = wait("the stand-in's token", || {
            std::fs::read_to_string(&file)
                .ok()
                .filter(|t| !t.trim().is_empty())
        })
        .await;
        let mut c =
            Client::open(&svapna_ipc::home::pipe_name_for_home(&self.home).expect("pipe")).await;
        let r = c
            .call(
                "daemon.hello",
                json!({
                    "protocolVersion": PROTO,
                    "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
                    "token": token.trim(),
                }),
            )
            .await;
        assert!(r.get("result").is_some(), "hello: {r}");
        c
    }

    /// An Auto chat on R, its clone ready.
    async fn chat(&self, c: &mut Client, w: &World) -> Chat {
        let (id, project) = new_chat(c, &w.repo).await;
        let chat = svapna_store::ChatId::parse(&id).expect("chat id");
        let store = svapna_store::Store::open(&self.home);
        let clone = wait("a ready clone", || {
            let record = store.read_workspace(&chat).ok().flatten()?;
            (record.state == svapna_protocol::WorkspaceState::Ready)
                .then(|| long(Path::new(&record.path.expect("the clone's path"))))
        })
        .await;
        assert_eq!(ack(c, &project).await["result"], json!({}));
        assert_eq!(set_mode(c, &id, "auto").await["result"], json!({}));
        Chat { id, project, clone }
    }

    /// Waits until the process says that it stopped at `at`.
    async fn stopped(&self, at: &str) {
        let want = format!("stopped {at}");
        wait(&want, || {
            self.lines
                .try_iter()
                .any(|l| l.contains(&want))
                .then_some(())
        })
        .await;
    }

    /// `TerminateProcess` on the daemon alone, then waits for its exit; no request may have gone to the wrong role.
    fn kill(mut self) {
        self.child.kill().expect("end the daemon");
        let _ = self.child.wait().expect("its exit");
        let sent = self.requests();
        assert!(!sent.contains("WRONG"), "{sent}");
    }

    fn requests(&self) -> String {
        std::fs::read_to_string(self.home.join("standin-requests.log")).unwrap_or_default()
    }
}

async fn go(c: &mut Client, chat: &str) {
    let message = json!([{ "text": "go", "origin": "typed" }]);
    let r = c
        .call("chat.send", json!({ "chatId": chat, "message": message }))
        .await;
    assert!(r.get("result").is_some(), "chat.send: {r}");
}

/// The daemon after the kill, in this process, its task resumed with these model replies and judge answers.
fn after(w: &World, home: Root, replies: Vec<Reply>, judge: Vec<svapna_judge::Verdict>) -> A {
    let (tt, fj) = (Tt::default(), Fj::new());
    tt.push_all(replies);
    for v in judge {
        fj.out(v);
    }
    A::on(w, home, tt, fj, &Opts::default())
}

/// Waits until the resumed task's replies are used up and the chat is idle.
async fn resumed(a: &A, chat: &str) {
    let deadline = Instant::now() + LIMIT;
    let is_done = || {
        a.tt.remaining() == 0
            && !stored(a, chat, "resumed").is_empty()
            && a.meta(chat)["state"] == "idle"
    };
    while !is_done() {
        let now = records(a.home(), chat);
        let left = a.tt.remaining();
        assert!(
            Instant::now() < deadline,
            "the resumed run hangs, {left} replies left: {now:#?}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// T-A3-80 [P]: a daemon killed while an Auto prompt waits: the prompt is cancelled, then its call gets `notRun`, and the resumed task's same call asks again.
#[tokio::test]
async fn t80_killed_while_a_prompt_waits() {
    let _turn = TURN.lock().await;
    let command = "echo ran > ran-80.txt";
    let (w, home) = (World::new("t80"), Root::new("a3-t80-home"));
    let script = [
        agent(command),
        light(NOT_SURE),
        strongly("ASK machineState"),
    ];
    let p = Proc::start(&w, &home, &script, None);
    let mut c = p.client().await;
    let ca = p.chat(&mut c, &w).await;
    go(&mut c, &ca.id).await;
    let first = wait("the prompt", || open_prompt(&records(&home.path, &ca.id))).await;
    assert_eq!(first["stop"]["kind"], "judge", "{first}");
    p.kill();
    let at_kill = records(&home.path, &ca.id).len();

    let a = after(
        &w,
        home,
        vec![rs(command), say("done")],
        vec![ask("machineState")],
    );
    let mut c = a.ready().await;
    let second = wait("the prompt again", || {
        open_prompt(&records(a.home(), &ca.id))
    })
    .await;
    assert_ne!(second["askId"], first["askId"]);
    assert_ne!(second["callId"], first["callId"]);
    assert_eq!(second["stop"], first["stop"]);
    let repaired = &records(a.home(), &ca.id)[at_kill..];
    assert_eq!(repaired[0]["type"], "permissionCancelled", "{repaired:#?}");
    assert_eq!(repaired[0]["askId"], first["askId"]);
    assert_eq!(repaired[1]["type"], "toolResult", "{repaired:#?}");
    assert_eq!(repaired[1]["callId"], first["callId"]);
    assert_eq!(repaired[1]["outcome"], "notRun");
    answered(&mut c, &ca.id, &second, "deny").await;
    resumed(&a, &ca.id).await;
    assert!(!ca.clone.join("ran-80.txt").exists(), "nothing ran");
    a.fj.done();
}

/// T-A3-80 [P]: a daemon killed right after it stored `allowForTask`: the call gets `notRun`, and after the restart the answer is evidence that lets the same call run.
#[tokio::test]
async fn t80_killed_after_the_answer() {
    let _turn = TURN.lock().await;
    let command = "echo ran > ran-80a.txt";
    let at = "after permissionAnswered";
    let (w, home) = (World::new("t80a"), Root::new("a3-t80a-home"));
    let script = [
        agent(command),
        light(NOT_SURE),
        strongly("ASK machineState"),
    ];
    let p = Proc::start(&w, &home, &script, Some(at));
    let mut c = p.client().await;
    let ca = p.chat(&mut c, &w).await;
    go(&mut c, &ca.id).await;
    let ask = wait("the prompt", || open_prompt(&records(&home.path, &ca.id))).await;
    let params = json!({ "chatId": ca.id, "askId": ask["askId"], "answer": "allowForTask" });
    let answering = tokio::spawn(async move { c.try_call("permission.answer", params).await });
    p.stopped(at).await;
    p.kill();
    assert_eq!(answering.await.expect("the client"), None);
    let at_kill = records(&home.path, &ca.id);
    let last = at_kill.last().expect("a record");
    assert_eq!(last["type"], "permissionAnswered", "{last}");
    assert_eq!(last["answer"], "allowForTask", "{last}");
    let marker = ca.clone.join("ran-80a.txt");
    assert!(!marker.exists(), "nothing ran before the kill");

    let a = after(
        &w,
        home,
        vec![rs(command), say("done"), say("done")],
        vec![allow_s("machineState")],
    );
    resumed(&a, &ca.id).await;
    let now = records(a.home(), &ca.id);
    let results = of(&now, "toolResult");
    assert_eq!(results[0]["callId"], ask["callId"]);
    assert_eq!(results[0]["outcome"], "notRun");
    assert_eq!(results[1]["outcome"], "ok", "{}", results[1]);
    assert_eq!(of(&now, "permissionAsked").len(), 1, "no second prompt");
    assert_eq!(of(&now, "permissionCancelled"), Vec::<Value>::new());
    assert_eq!(a.fj.last().evidence.task_allows.len(), 1);
    assert!(marker.exists(), "the evidence let the same call run");
    a.fj.done();
}

/// T-A3-81 [P]: a daemon killed in a judge call: the call gets `notRun`, with no verdict and no prompt.
#[tokio::test]
async fn t81_killed_in_a_judge_call() {
    let _turn = TURN.lock().await;
    let command = "echo ran > ran-81.txt";
    let (w, home) = (World::new("t81"), Root::new("a3-t81-home"));
    let hang = |path: &str| json!({ "path": path, "status": 200, "steps": [{ "hang": true }] });
    let script = [agent(command), hang(DECISIONS), hang(&stream(STRONG))];
    let p = Proc::start(&w, &home, &script, None);
    let mut c = p.client().await;
    let ca = p.chat(&mut c, &w).await;
    go(&mut c, &ca.id).await;
    wait("the judge's call", || {
        p.requests().contains(DECISIONS).then_some(())
    })
    .await;
    p.kill();
    let at_kill = records(&home.path, &ca.id);
    let call = of(&at_kill, "toolCall").pop().expect("the call");
    assert!(of(&at_kill, "toolResult").is_empty(), "{at_kill:#?}");

    let a = after(&w, home, vec![say("done")], Vec::new());
    resumed(&a, &ca.id).await;
    let now = records(a.home(), &ca.id);
    let results = of(&now, "toolResult");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["callId"], call["callId"]);
    assert_eq!(results[0]["outcome"], "notRun");
    for kind in ["autoVerdict", "permissionAsked", "permissionCancelled"] {
        assert_eq!(of(&now, kind), Vec::<Value>::new(), "{kind}");
    }
    assert!(!ca.clone.join("ran-81.txt").exists(), "nothing ran");
    assert_eq!(a.fj.calls(), 0, "the cut call isn't judged again by itself");
}

/// T-A3-81 [P]: a daemon killed right after it stored an allowing verdict: the verdict stays, the call gets `notRun`, and nothing ran.
#[tokio::test]
async fn t81_killed_after_the_verdict() {
    let _turn = TURN.lock().await;
    let command = "echo ran > ran-81a.txt";
    let at = "after autoVerdict";
    let (w, home) = (World::new("t81a"), Root::new("a3-t81a-home"));
    let p = Proc::start(&w, &home, &[agent(command), light(SURE)], Some(at));
    let mut c = p.client().await;
    let ca = p.chat(&mut c, &w).await;
    go(&mut c, &ca.id).await;
    p.stopped(at).await;
    p.kill();
    let verdicts = of(&records(&home.path, &ca.id), "autoVerdict");
    assert_eq!(verdicts.len(), 1);
    assert_eq!(verdicts[0]["outcome"], "allowed");
    let marker = ca.clone.join("ran-81a.txt");
    assert!(!marker.exists(), "nothing ran before the kill");

    let a = after(&w, home, vec![say("done")], Vec::new());
    resumed(&a, &ca.id).await;
    let now = records(a.home(), &ca.id);
    assert_eq!(of(&now, "autoVerdict"), verdicts, "the verdict stays");
    let results = of(&now, "toolResult");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["callId"], verdicts[0]["callId"]);
    assert_eq!(results[0]["outcome"], "notRun");
    assert!(!marker.exists(), "the restart ran nothing");
    assert_eq!(a.fj.calls(), 0);

    a.fj.out(allow_l());
    script(&a, vec![rs(command)]);
    let mut c = a.ready().await;
    let _ = run(&a, &mut c, &ca.id, never).await;
    assert!(marker.exists(), "the command does run once it is allowed");
    a.fj.done();
}

/// T-A3-66 [P]: a script's copy stays after a kill, with its prompt stored or not, until the chat is deleted.
#[tokio::test]
async fn t66_copies_after_a_kill() {
    let _turn = TURN.lock().await;
    let at = "before permissionAsked";
    let (w, home) = (World::new("t66k"), Root::new("a3-t66k-home"));
    let p = Proc::start(&w, &home, &[agent("./n.sh")], Some(at));
    let mut c = p.client().await;
    let ca = p.chat(&mut c, &w).await;
    let script_file = ca.clone.join("n.sh");
    std::fs::write(&script_file, "echo one\r\n").expect("script");
    let folder = home.path.join("chats").join(&ca.id).join("scripts");
    let copies = || -> Vec<Vec<u8>> {
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut all: Vec<Vec<u8>> = files
            .map(|f| std::fs::read(f.path()).expect("a copy"))
            .collect();
        all.sort();
        all
    };
    go(&mut c, &ca.id).await;
    p.stopped(at).await;
    p.kill();
    let asked = |home: &Path| of(&records(home, &ca.id), "permissionAsked");
    assert_eq!(asked(&home.path), Vec::<Value>::new(), "no record of it");
    assert_eq!(copies(), [b"echo one\r\n"], "a copy with no record");

    std::fs::write(&script_file, "echo two\n").expect("script");
    let p = Proc::start(&w, &home, &[agent("./n.sh")], None);
    let prompt = wait("the prompt", || open_prompt(&records(&home.path, &ca.id))).await;
    p.kill();
    let both: [&[u8]; 2] = [b"echo one\r\n", b"echo two\n"];
    assert_eq!(copies(), both);

    // Cut off twice in a row, the task waits for the user.
    let a = after(&w, home, Vec::new(), Vec::new());
    let mut c = a.ready().await;
    assert_eq!(copies(), both, "both stay over a restart");
    let shown = &prompt["scripts"][0];
    let r = c
        .call(
            "permission.scriptText",
            json!({ "chatId": ca.id, "askId": prompt["askId"], "path": shown["path"] }),
        )
        .await;
    assert_eq!(r["result"]["content"], "echo two\n", "{r}");
    let r = c.call("chat.delete", json!({ "chatId": ca.id })).await;
    assert!(r.get("result").is_some(), "{r}");
    assert!(!folder.exists(), "deleting the chat deletes both");
}

/// T-A3-82 [P]: after a kill during a held script, the task's state equals the live one field by field, it still decides the same, and the script's handle is gone.
#[tokio::test]
async fn t82_state_and_handles_after_a_kill() {
    let _turn = TURN.lock().await;
    let (w, home) = (World::new("t82k"), Root::new("a3-t82k-home"));
    std::fs::write(
        w.repo.join("w.sh"),
        "touch w82.started\nfor i in $(seq 600); do [ -f w82.go ] && break; sleep 0.1; done\n",
    )
    .expect("script");
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "a waiting script"]);
    let mut script = vec![agent("./p1.sh"), agent("./p2.sh")];
    for (command, answer) in [
        ("echo task-82", "ASK machineState"),
        ("echo b1", "BLOCK otherProcesses"),
        ("echo b2", "BLOCK sendingDataOut"),
        ("echo d1", "ASK publishing"),
        ("echo d2", "ASK publishing"),
    ] {
        script.extend([agent(command), light(NOT_SURE), strongly(answer)]);
    }
    script.extend([agent("echo d2"), agent("./w.sh"), light(SURE)]);
    let p = Proc::start(&w, &home, &script, None);
    let mut c = p.client().await;
    let ca = p.chat(&mut c, &w).await;
    for name in ["p1.sh", "p2.sh"] {
        std::fs::write(ca.clone.join(name), format!("echo {name}\n")).expect("script");
    }
    go(&mut c, &ca.id).await;
    let started = ca.clone.join("w82.started");
    let answers = |p: &Value| match p["stop"]["kind"].as_str() {
        Some("structural" | "deniedInTask") => "allowOnce",
        _ if p["summary"] == "echo task-82" => "allowForTask",
        _ => "deny",
    };
    answering(&home.path, &mut c, &ca.id, answers, |_| started.exists()).await;
    let held = ca.clone.join("w.sh");
    assert!(!writable(&held), "held while it runs");
    let control = home.path.join("control");
    std::fs::create_dir_all(&control).expect("control");
    std::fs::write(control.join("book"), "").expect("ask for the book");
    let given = home.path.join("standin-book.json");
    let live: Value = wait("the live book", || {
        serde_json::from_slice(&std::fs::read(&given).ok()?).ok()
    })
    .await;
    p.kill();
    wait("the script's handle gone", || {
        std::fs::remove_file(&held).ok()
    })
    .await;
    for (field, entries) in [("pins", 2), ("allows", 1), ("sticky", 2), ("blocks", 2)] {
        let got = live[field].as_array().map(Vec::len);
        assert_eq!(got, Some(entries), "{field}: {live:#}");
    }
    assert_eq!(live["denied"].as_array().map(Vec::len), Some(1), "{live:#}");

    let open = gate();
    let first = rs("echo b1").with_step(0, crate::support::Step::Gate(open.clone()));
    let replies = vec![
        first,
        rs("echo d1"),
        rs("echo b3"),
        rs("./p1.sh"),
        say("done"),
        say("done"),
    ];
    let a = after(&w, home, replies, vec![block("otherProcesses"), allow_l()]);
    let mut c = a.ready().await;
    let rebuilt = wait("the rebuilt book", || {
        let asked = a.tt.model_requests().len() == 1;
        a.live_book().filter(|_| asked)
    })
    .await;
    let mut rebuilt = crate::book::fields(&rebuilt);
    let mut live = live;
    let earlier = |book: &mut Value| -> Vec<Value> {
        let field = book["earlier"].take();
        field.as_array().expect("earlier").clone()
    };
    let (was, now) = (earlier(&mut live), earlier(&mut rebuilt));
    assert_eq!(now[..was.len()], was[..], "the calls before the cut one");
    assert_eq!(rebuilt, live);

    let before = of(&records(a.home(), &ca.id), "permissionAsked").len();
    open.add_permits(1);
    answering(
        a.home(),
        &mut c,
        &ca.id,
        |_| "deny",
        |_| a.tt.remaining() == 0 && a.meta(&ca.id)["state"] == "idle",
    )
    .await;
    let kinds: Vec<Value> = of(&records(a.home(), &ca.id), "permissionAsked")
        .split_off(before)
        .iter()
        .map(|p| p["stop"]["kind"].clone())
        .collect();
    assert_eq!(kinds, ["deniedInTask", "thirdBlock"]);
    let results = results(&a, &ca.id);
    let [repeat, .., pinned] = &results[results.len() - 4..] else {
        panic!("{results:?}")
    };
    assert!(
        repeat.1.starts_with("Auto mode already blocked"),
        "{repeat:?}"
    );
    assert_eq!(pinned.0, "ok", "{pinned:?}");
    assert_eq!(a.fj.calls(), 2, "only b3 and the pinned script were judged");
    let judged = a.fj.last();
    assert_eq!(judged.evidence.pins.len(), 1, "{judged:?}");
    let by_user = |d: &&svapna_judge::TaskDenial| d.by == DenialBy::User;
    assert_eq!(judged.task_denials.iter().filter(by_user).count(), 4);
    a.fj.done();
}
