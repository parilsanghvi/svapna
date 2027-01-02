//! Only svapna's own Stop is the user's Stop, whatever a command says: T-431-01 to 05 of i426-repairs-tests.md.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;
use crate::rewrite::{MARK, rewrite, without_marks, without_the_stop};

const WORDS: &str = "echo 'interrupted by the user'";

fn held(g: &std::sync::Arc<tokio::sync::Semaphore>) -> Reply {
    say("x").with_step(0, Step::Gate(g.clone()))
}

/// Answers every prompt of the chat until `is_so`.
async fn allow_until(c: &mut Client, chat: &str, what: &str, mut is_so: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while !is_so() {
        assert!(std::time::Instant::now() < deadline, "never: {what}");
        if let Some(n) = c.chat_event(chat, Duration::from_millis(50)).await
            && n["event"]["type"] == "permissionAsked"
        {
            let _ = answer(c, chat, &n["event"], "allowOnce").await;
        }
    }
}

/// A chat whose call is over and whose next model call is held, with a message queued.
async fn at_its_next_call(
    d: &D,
    c: &mut Client,
    w: &World,
    part: &Value,
    g: &std::sync::Arc<tokio::sync::Semaphore>,
) -> String {
    let (chat, _, clone) = clone_chat(d, c, w).await;
    std::fs::write(clone.join("words.txt"), "interrupted by the user\n").expect("a file");
    let asked = d.tt.model_requests().len();
    d.tt.push_all([calls(std::slice::from_ref(part)), held(g)]);
    let r = d.send(c, &chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    allow_until(c, &chat, "the next call", || {
        d.tt.model_requests().len() == asked + 2
    })
    .await;
    let spans = json!([{ "text": "one more", "origin": "typed" }]);
    let r = c
        .call("chat.queue", json!({ "chatId": chat, "spans": spans }))
        .await;
    assert_eq!(r["result"]["delivered"], false, "{r}");
    chat
}

/// Starts svapna on the image with answers ready from the first moment.
async fn start_with(
    w: &World,
    image: Root,
    d: &D,
    replies: impl IntoIterator<Item = Reply>,
    opts: &Opts,
) -> D {
    let tt = Tt::default();
    tt.push_all(replies);
    let d = start_on(w, image, tt, d.keys.clone(), d.key.clone(), opts);
    let _ = d.client().await;
    d
}

fn is_user_stop(record: &Value) -> bool {
    record["kind"] == "userStopped" || record["reason"] == "userStopped"
}

fn said(d: &D, chat: &str, text: &str) -> usize {
    let all = recs(d, chat, "userMessage");
    all.iter()
        .filter(|one| one["spans"][0]["text"] == text)
        .count()
}

fn queue_of(d: &D, chat: &str, list: &str) -> usize {
    let text = std::fs::read_to_string(d.chat_dir(chat).join("queue.json"));
    let queue = text.map_or(Value::Null, |text| {
        serde_json::from_str(&text).expect("the queue")
    });
    queue[list].as_array().map_or(0, Vec::len)
}

fn ends(d: &D, chat: &str) -> [Value; 2] {
    let mut all = d.messages(chat);
    let state = all.pop().expect("a state");
    [all.pop().expect("an error"), state]
}

/// T-431-01 a to d and g: a call that fails or ends by itself with the words is no Stop; the cut run goes on once and takes the queued message, also from records without the mark.
#[tokio::test]
async fn t431_01_a_command_that_says_so() {
    let w = world("t431a");
    let d = start(&w, "p25-t431a", &Opts::default());
    let mut c = d.client().await;
    let slow = json!({ "command": format!("{WORDS}; sleep 30"), "timeoutSeconds": 1 });
    let rows = [
        (
            "in the middle",
            sh(&format!("echo 1; {WORDS}; echo 2; exit 1")),
        ),
        ("the last line", sh(&format!("echo 1; {WORDS}; exit 1"))),
        ("the only one", sh(&format!("{WORDS}; exit 1"))),
        (
            "as a stopped command ends",
            sh(&format!(
                "echo 1; echo '[stopped by the user]'; {WORDS}; exit 1"
            )),
        ),
        ("too slow", call("run_shell", &slow)),
        ("it went well", sh(WORDS)),
        ("a file", rd("words.txt")),
    ];
    let g = gate();
    let mut chats = Vec::new();
    for (row, part) in &rows {
        let chat = at_its_next_call(&d, &mut c, &w, part, &g).await;
        let result = results_of(&d, &chat).pop().expect("a result");
        let is_ok = matches!(*row, "it went well" | "a file");
        assert_eq!(result.1 == "ok", is_ok, "{row}: {result:?}");
        assert!(
            result.2.contains("interrupted by the user"),
            "{row}: {result:?}"
        );
        for record in recs(&d, &chat, "toolResult") {
            assert_ne!(record[MARK], true, "{row}: {record}");
        }
        chats.push((*row, chat));
    }
    for is_older in [false, true] {
        let image = crash_image(&d, "t431a");
        if is_older {
            for (_, chat) in &chats {
                rewrite(&image.path, chat, |all| {
                    without_marks(all);
                });
            }
        }
        let replies = (0..3 * chats.len()).map(|_| say("Done."));
        let now = start_with(&w, image, &d, replies, &Opts::default()).await;
        for (row, chat) in &chats {
            let at = format!("{row}, older: {is_older}");
            eventually(&at, || said(&now, chat, "one more") == 1).await;
            assert_eq!(recs(&now, chat, "resumed").len(), 1, "{at}");
            assert_eq!(queue_of(&now, chat, "returned"), 0, "{at}");
            let all = now.messages(chat);
            assert!(!all.iter().any(is_user_stop), "{at}: {all:#?}");
        }
        let _ = now.daemon.stop().await.expect("stop");
    }
}

/// T-431-02: where nothing goes on by itself the chat was cut off by the restart, not stopped by the user, and can be continued.
#[tokio::test]
async fn t431_02_it_was_the_restart() {
    let w = world("t431b");
    let d = start(&w, "p25-t431b", &Opts::default());
    let mut c = d.client().await;
    let part = sh(&format!("echo 1; {WORDS}; echo 2; exit 1"));
    let g = gate();
    let chat = at_its_next_call(&d, &mut c, &w, &part, &g).await;
    let once = crash_image(&d, "t431b1");
    let again = crash_image(&d, "t431b2");
    let resumed = start_with(&w, again, &d, [held(&g)], &Opts::default()).await;
    eventually("the resumed run", || resumed.tt.model_requests().len() == 1).await;
    let twice = crash_image(&resumed, "t431b3");
    for (row, image, opts) in [
        ("resume off", once, with_config(NO_RESUME)),
        ("cut again", twice, Opts::default()),
    ] {
        let now = start_with(&w, image, &d, [say("Done."), say("Done.")], &opts).await;
        let [error, state] = ends(&now, &chat);
        assert_eq!(error["kind"], "interruptedByRestart", "{row}: {error}");
        assert_eq!(state["state"], "stopped", "{row}: {state}");
        assert_eq!(state["reason"], "interruptedByRestart", "{row}: {state}");
        let all = now.messages(&chat);
        assert!(!all.iter().any(is_user_stop), "{row}: {all:#?}");
        let mut c = now.client().await;
        let r = c.call("chat.resume", json!({ "chatId": chat })).await;
        assert!(r.get("result").is_some(), "{row}: {r}");
        eventually(row, || !now.tt.model_requests().is_empty()).await;
        let _ = now.daemon.stop().await.expect("stop");
    }
}

/// Puts a message in the queue file, as it was when svapna was cut off.
fn with_one_queued(home: &Path, chat: &str) {
    let one = json!({
        "queueId": "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
        "spans": [{ "text": "one more", "origin": "typed" }],
    });
    let queue = json!({ "v": 1, "pending": [one], "returned": [] });
    let file = home.join("chats").join(chat).join("queue.json");
    std::fs::write(file, queue.to_string()).expect("the queue");
}

/// The chat of a task that the user stopped in the middle of `parts`, once `started` is in its copy or its prompt is up.
async fn stopped_in(d: &D, c: &mut Client, w: &World, parts: &[Value], asks: bool) -> String {
    let (chat, _, clone) = clone_chat(d, c, w).await;
    d.tt.push(calls(parts));
    let r = d.send(c, &chat, "go").await;
    assert!(r.get("result").is_some(), "{r}");
    if asks {
        let _ = until(c, &chat, "permissionAsked").await;
    } else {
        let started = clone.join("started");
        allow_until(c, &chat, "the command", || started.exists()).await;
    }
    let r = c.call("chat.cancel", json!({ "chatId": chat })).await;
    assert!(r.get("result").is_some(), "{r}");
    eventually("the Stop", || {
        d.daemon.running_tasks() == 0
            && recs(d, &chat, "taskState")
                .last()
                .is_some_and(|one| one["reason"] == "userStopped")
    })
    .await;
    chat
}

/// T-431-03 a, b, e and f, and 04: cut after any record of a Stop from the first result on, the Stop is completed and nothing goes on, also where the result is its only trace and without the mark.
#[tokio::test]
async fn t431_03_and_04_a_real_stop() {
    let wait = "touch started; sleep 60";
    let rows = [
        ("no output", vec![sh(wait)], false),
        (
            "three lines",
            vec![sh(&format!("echo 1; echo 2; echo 3; {wait}"))],
            false,
        ),
        (
            "cut output",
            vec![sh(&format!("seq 1 40000; {wait}"))],
            false,
        ),
        ("the words", vec![sh(&format!("{WORDS}; {wait}"))], false),
        ("two calls", vec![sh(wait), rd("src/a.txt")], false),
        ("a prompt", vec![sh("true")], true),
    ];
    for (row, parts, asks) in rows {
        let w = world("t431c");
        let d = start(&w, "p25-t431c", &Opts::default());
        let mut c = d.client().await;
        let chat = stopped_in(&d, &mut c, &w, &parts, asks).await;
        let all = d.messages(&chat);
        let first = all.iter().position(|one| one["type"] == "toolResult");
        let first = first.expect("a result") + 1;
        for kept in first..=all.len() {
            for (trace, has_request, has_mark) in [
                ("all", true, true),
                ("no request", false, true),
                ("an older one", false, false),
            ] {
                let at = format!("{row}, {kept} of {}, {trace}", all.len());
                let image = crash_image(&d, "t431c");
                rewrite(&image.path, &chat, |all| {
                    all.truncate(kept);
                    if !has_request {
                        without_the_stop(all);
                    }
                    if !has_mark {
                        assert!(without_marks(all) > 0, "{at}: no mark was stored");
                    }
                });
                with_one_queued(&image.path, &chat);
                let now = start_with(&w, image, &d, [], &Opts::default()).await;
                let [error, state] = ends(&now, &chat);
                assert_eq!(error["kind"], "userStopped", "{at}: {error}");
                assert_eq!(state["reason"], "userStopped", "{at}: {state}");
                let results = results_of(&now, &chat);
                assert_eq!(results.len(), parts.len(), "{at}: {results:?}");
                for (_, outcome, text) in &results[1..] {
                    assert_eq!(outcome, "notRun", "{at}");
                    assert_eq!(text, "not run: interrupted by the user", "{at}");
                }
                eventually(&at, || queue_of(&now, &chat, "returned") == 1).await;
                assert_eq!(queue_of(&now, &chat, "pending"), 0, "{at}");
                let after = now.messages(&chat);
                let now = restart(&w, now, &Opts::default()).await;
                let _ = now.client().await;
                assert_eq!(now.messages(&chat), after, "{at}: a second start");
                assert!(recs(&now, &chat, "resumed").is_empty(), "{at}");
                assert_eq!(now.tt.model_requests().len(), 0, "{at}");
                let _ = now.daemon.stop().await.expect("stop");
            }
        }
        let _ = d.daemon.stop().await.expect("stop");
    }
}

/// T-431-05: an earlier run's Stop says nothing of the run that was cut, which goes on.
#[tokio::test]
async fn t431_05_only_the_cut_run() {
    let w = world("t431d");
    let d = start(&w, "p25-t431d", &Opts::default());
    let mut c = d.client().await;
    let parts = [sh("touch started; sleep 60")];
    let chat = stopped_in(&d, &mut c, &w, &parts, false).await;
    let g = gate();
    d.tt.push(held(&g));
    let r = d.send(&mut c, &chat, "go on").await;
    assert!(r.get("result").is_some(), "{r}");
    eventually("its run", || d.tt.model_requests().len() == 2).await;
    for has_request in [true, false] {
        let image = crash_image(&d, "t431d");
        if !has_request {
            rewrite(&image.path, &chat, without_the_stop);
        }
        // The second is for the reminder of the file that the command made.
        let replies = [say("Done."), say("Done.")];
        let now = start_with(&w, image, &d, replies, &Opts::default()).await;
        eventually("it goes on", || {
            !now.tt.model_requests().is_empty() && now.daemon.running_tasks() == 0
        })
        .await;
        assert_eq!(recs(&now, &chat, "resumed").len(), 1);
        let errors = recs(&now, &chat, "error");
        let stops = errors.iter().filter(|one| is_user_stop(one)).count();
        assert_eq!(stops, 1, "the old Stop stays as it was: {errors:?}");
        let _ = now.daemon.stop().await.expect("stop");
    }
}
