//! Which messages look, what the model is told, a Stop, waiting work and two chats: T-CU-01, 02, 03, 06 a and c, 34, 50, 51, 53, 55 and 56.

use std::os::windows::fs::OpenOptionsExt;
use std::time::Duration;

use serde_json::{Value, json};

use crate::x::*;

/// T-CU-01, 51 a: the next task reads the folder as the user left it, told once, and the folder is as it was.
#[tokio::test]
async fn t01_three_edits_between_two_tasks() {
    let l = L::new("cu01").await;
    l.done(&[m(UTIL)]).await;
    let on = copy_head(&l);
    edits(&l);
    let (before, seq) = (l.snap(), l.last_seq());
    let asked = l.g.d.tt.model_requests().len();
    let reads = [rd(DOC), rd(NEW), rd(GONE)];
    let task = l
        .closing(vec![calls(&reads), calls(&[finish("read them")])])
        .await;
    let base = taken(&l, &on, &[NEW], &[DOC], &[GONE]);
    assert_eq!(start_commit(&l, &task), base);
    assert_eq!(l.snap(), before, "the folder");
    assert_eq!(order(&l, seq)[..3], ["caughtUp", "caughtUp", "userMessage"]);
    let note = format!(
        "{MARK}The user's folder changed since your last task. Your copy now has these files as they are there: \"{DOC}\", \"{NEW}\". These are gone: \"{GONE}\". Read them before you rely on what you remember."
    );
    assert_eq!(notes(&l, "caughtUp"), [note.clone()]);
    let requests = l.g.d.tt.model_requests();
    let first = contents(&requests[asked]);
    let at = first.iter().position(|(_, text)| *text == note);
    let at = at.unwrap_or_else(|| panic!("the note in full: {first:#?}"));
    assert_eq!(first[at + 1], ("user".to_owned(), "go".to_owned()));
    let read = response_text(&requests[asked + 1], "read");
    let last = &read[read.len() - 3..];
    assert!(last[0].contains("by the user"), "{last:?}");
    assert!(last[1].contains("new by the user"), "{last:?}");
    assert!(!last[2].contains("v1"), "it is gone: {last:?}");
    open(&l).await;
    let last = l.g.d.tt.model_requests().pop().expect("a request");
    let told = contents(&last).iter().filter(|(_, t)| *t == note).count();
    assert_eq!(told, 1, "still once at the next task");
    l.audit().await;
}

/// T-CU-02 a, 51 i: the first message of a chat looks too, from the copy as it was made.
#[tokio::test]
async fn t02_a_the_first_message() {
    let l = L::new("cu02a").await;
    let on = copy_head(&l);
    l.user(DOC, "by the user\n");
    open(&l).await;
    taken(&l, &on, &[], &[DOC], &[]);
    let note = format!(
        "{MARK}The user's folder changed since your last task. Your copy now has these files as they are there: \"{DOC}\". Read them before you rely on what you remember."
    );
    assert_eq!(notes(&l, "caughtUp"), [note]);
}

/// T-CU-02 b: the message after a discarded task looks.
#[tokio::test]
async fn t02_b_after_a_discard() {
    let l = L::new("cu02b").await;
    let on = copy_head(&l);
    l.leave(&[m(APP)]).await;
    l.act_ok("discard").await;
    l.user(DOC, "by the user\n");
    open(&l).await;
    taken(&l, &on, &[], &[DOC], &[]);
    assert_eq!(in_copy(&l, APP).as_deref(), Some("v1\n"));
}

/// T-CU-02 c: a queued message that opens the next task looks, once.
#[tokio::test]
async fn t02_c_a_queued_message() {
    let l = L::new("cu02c").await;
    let on = copy_head(&l);
    let held = gate();
    let mut c = l.listen().await;
    let asked = l.g.d.tt.model_requests().len();
    l.g.d.tt.push_all([
        calls(&[finish("one")]).with_step(0, Step::Gate(held.clone())),
        calls(&[finish("two")]),
    ]);
    let r = l.g.d.send(&mut c, l.id(), "one").await;
    assert!(r.get("result").is_some(), "{r}");
    let tt = &l.g.d.tt;
    eventually("the held call", || tt.model_requests().len() > asked).await;
    let spans = json!([{ "text": "two", "origin": "typed" }]);
    let queued = json!({ "chatId": l.id(), "spans": spans });
    let r = c.call("chat.queue", queued).await;
    assert!(r.get("result").is_some(), "{r}");
    l.user(DOC, "by the user\n");
    held.add_permits(1);
    eventually("the second task's end", || {
        l.recs("taskFinished").len() == 2
    })
    .await;
    taken(&l, &on, &[], &[DOC], &[]);
    assert_eq!(told(&l), 2, "one take");
    assert_eq!(notes(&l, "caughtUp").len(), 1);
}

/// T-CU-02 d, e: no look while a task is open, and none for what closes it; the next task takes it all in.
#[tokio::test]
async fn t02_d_e_an_open_task() {
    for close in ["go on", "markDone", "close", "discard"] {
        let l = L::new(&format!("cu02{close}")).await;
        let on = copy_head(&l);
        l.leave(&[m(UTIL)]).await;
        l.user(DOC, "by the user\n");
        if close == "go on" {
            l.closing(vec![calls(&[finish("done")])]).await;
        } else {
            l.act_ok(close).await;
        }
        assert_eq!(told(&l), 0, "{close}");
        assert_eq!(in_copy(&l, DOC).as_deref(), Some("v1\n"), "{close}");
        if close == "close" {
            l.click().await;
        }
        let on = if close == "discard" {
            on
        } else {
            copy_head(&l)
        };
        open(&l).await;
        taken(&l, &on, &[], &[DOC], &[]);
    }
}

/// T-CU-02 f: a chat that can only read has no catch-up.
#[tokio::test]
async fn t02_f_a_read_only_chat() {
    let w = crate::h25::world("cu02f");
    let d = start(&w, "cu02f", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &w.plain).await;
    assert!(clone_of(&d, &chat).await.is_none());
    std::fs::write(w.plain.join("a.txt"), "by the user\n").expect("write");
    d.tt.push(say("hello"));
    let _ = d.run(&mut c, &chat, "hi").await;
    let ours = |r: &&Value| r["type"] == "caughtUp" || r["type"] == "catchUpSkipped";
    assert_eq!(d.messages(&chat).iter().filter(ours).count(), 0);
    let at = json!({ "chatId": chat, "branch": "main", "headCommit": null });
    let r = c.call("chat.moveBranch", at).await;
    assert_eq!(reason(&r), Some("readOnly"), "{r}");
}

const MANY: usize = 15_000;

/// So many new files that a look at them takes a while.
fn many(l: &L) {
    let dir = l.g.w.repo.join("many");
    for n in 0..MANY {
        let dir = dir.join(format!("{}", n / 500));
        if n % 500 == 0 {
            std::fs::create_dir_all(&dir).expect("mkdir");
        }
        std::fs::write(dir.join(format!("{n}.txt")), format!("{n}\n")).expect("write");
    }
}

/// Waits until a look that is under way was announced (A2).
async fn announced(c: &mut Client, id: &str) {
    loop {
        let note = c.next_note(Duration::from_secs(60)).await.expect("a look");
        let ours = note["method"] == "chat.workspace" && note["params"]["chatId"] == id;
        if ours && note["params"]["catchingUp"] == true {
            return;
        }
    }
}

/// T-CU-03 a, b, 17 a: during the look the chat is busy; a Stop ends it with nothing stored and the message refused, and the next one takes everything in.
#[tokio::test]
async fn t03_busy_and_stopped() {
    let l = L::new("cu03").await;
    let on = copy_head(&l);
    many(&l);
    let before = state(&l);
    let at = here(&l);
    let (mut sender, mut other) = (l.listen().await, l.listen().await);
    let sent = async { l.g.d.send_once(&mut sender, l.id(), "go").await };
    let stop = async {
        announced(&mut other, l.id()).await;
        let one = json!({ "chatId": l.id() });
        for method in ["task.markDone", "chat.delete"] {
            let r = other.call(method, one.clone()).await;
            assert_eq!(reason(&r), Some("chatBusy"), "{method}: {r}");
        }
        let r = l.g.d.send_once(&mut other, l.id(), "more").await;
        assert_eq!(reason(&r), Some("chatBusy"), "{r}");
        let mut named = at.clone();
        named["chatId"] = json!(l.id());
        let r = other.call("chat.moveBranch", named).await;
        assert_eq!(reason(&r), Some("chatBusy"), "{r}");
        other.call("chat.stop", one).await
    };
    let (sent, stopped) = tokio::join!(sent, stop);
    assert!(stopped.get("result").is_some(), "{stopped}");
    assert_eq!(reason(&sent), Some("stopped"), "{sent}");
    assert_eq!(state(&l), before, "nothing is stored");
    assert!(workspace(&l).await.get("catchingUp").is_none(), "it ended");
    open(&l).await;
    let record = l.trecs("caughtUp").pop().expect("taken");
    assert_eq!(
        record["totals"]["added"],
        json!(MANY),
        "{}",
        record["totals"]
    );
    let base = word(&record["base"]);
    assert_eq!(parents(&l.chat().clone, &base), [on]);
    assert_eq!(notes(&l, "caughtUp").len(), 1);
}

/// T-CU-03 b: a Stop during the look of a queued message leaves it in the queue.
#[tokio::test]
async fn t03_b_a_queued_message_stays() {
    let l = L::new("cu03q").await;
    many(&l);
    let before = state(&l);
    let (mut sender, mut other) = (l.listen().await, l.listen().await);
    let spans = json!([{ "text": "later", "origin": "typed" }]);
    let queued = json!({ "chatId": l.id(), "spans": spans });
    let sent = sender.call("chat.queue", queued);
    let stop = async {
        announced(&mut other, l.id()).await;
        other.call("chat.stop", json!({ "chatId": l.id() })).await
    };
    let (sent, stopped) = tokio::join!(sent, stop);
    assert!(stopped.get("result").is_some(), "{stopped}");
    assert_eq!(reason(&sent), Some("stopped"), "{sent}");
    assert_eq!(state(&l), before, "nothing is stored");
}

/// T-CU-03 f: a daemon that quits during the look stores nothing of the message.
#[tokio::test]
async fn t03_f_the_daemon_quits() {
    let l = L::new("cu03f").await;
    many(&l);
    let before = state(&l);
    let (mut sender, mut other) = (l.listen().await, l.listen().await);
    let id = l.id().to_owned();
    let params = json!({ "chatId": id, "message": [{ "text": "go", "origin": "typed" }] });
    let sent = tokio::spawn(async move { sender.try_call("chat.send", params).await });
    announced(&mut other, &id).await;
    let l = l.restart().await;
    let sent = sent.await.expect("the sender");
    assert!(sent.is_none_or(|r| r.get("error").is_some()), "not taken");
    assert_eq!(state(&l), before, "nothing is stored");
}

/// T-CU-06 a: work held on a clash keeps the folder's changes out until it is brought in.
#[tokio::test]
async fn t06_a_work_held_on_a_clash() {
    let l = L::new("cu06a").await;
    let task = l.leave(&[m(APP)]).await;
    l.user(APP, "mine\n");
    l.act_ok("markDone").await;
    assert_eq!(l.trail(), ["held clash"]);
    let tip = copy_head(&l);
    l.user(DOC, "by the user\n");
    let next = open(&l).await;
    skipped(&l, "waiting");
    assert_eq!(notes(&l, "caughtUp"), [""; 0]);
    assert_eq!(start_commit(&l, &next), tip);
    assert_eq!(in_copy(&l, DOC).as_deref(), Some("v1\n"));
    l.user(APP, "v1\n");
    let r = l.click().await;
    assert_eq!(r["broughtBack"], true, "{r}");
    assert!(words(&r["taskIds"]).contains(&task), "{r}");
    let on = copy_head(&l);
    open(&l).await;
    taken(&l, &on, &[], &[DOC], &[]);
}

/// T-CU-06 c: a task closed with Close task waits in the same way.
#[tokio::test]
async fn t06_c_closed_with_close_task() {
    let l = L::new("cu06c").await;
    l.abandoned(&[m(APP)]).await;
    l.user(DOC, "by the user\n");
    open(&l).await;
    skipped(&l, "waiting");
    open(&l).await;
    assert_eq!(l.trecs("catchUpSkipped").len(), 1, "one line");
    assert_eq!(l.click().await["broughtBack"], true);
    let on = copy_head(&l);
    open(&l).await;
    taken(&l, &on, &[], &[DOC], &[]);
}

/// T-CU-34: nothing changed, so nothing is stored, sent or said, whatever the user did in between.
#[tokio::test]
async fn t34_nothing_changed() {
    let mut l = L::new("cu34").await;
    l.done(&[m(UTIL)]).await;
    let tip = copy_head(&l);
    for row in ["untouched", "committed", "taken back", "restarted", "again"] {
        match row {
            "committed" => commit(&l, "svapna's work"),
            "taken back" => {
                l.user(DOC, "edited\n");
                l.user(DOC, "v1\n");
            }
            "restarted" => l = l.restart().await,
            _ => {}
        }
        open(&l).await;
        assert_eq!(told(&l), 0, "{row}");
        assert_eq!(copy_head(&l), tip, "{row}");
    }
    let last = l.g.d.tt.model_requests().pop().expect("a request");
    assert!(!texts(&last).contains("The user's folder"), "no note");
}

/// T-CU-50 a, d: each chat takes the other's brought-back work in, and both changes of one file end in the folder.
#[tokio::test]
async fn t50_two_chats_on_one_folder() {
    let l = L::world(
        "cu50",
        |repo| std::fs::write(repo.join("src/app.rs"), numbered("line")).expect("write"),
        |_| {},
    )
    .await
    .and_chat()
    .await;
    l.at(1);
    l.done(&[ed(APP, "line 2\n", "line 2 by b\n")]).await;
    l.at(0);
    let on = copy_head(&l);
    l.done(&[ed(APP, "line 18\n", "line 18 by a\n")]).await;
    taken(&l, &on, &[], &[APP], &[]);
    let text = l.text(APP).expect("the file");
    assert!(text.contains("line 2 by b\n"), "{text}");
    assert!(text.contains("line 18 by a\n"), "{text}");
    assert_eq!(l.trail(), ["bringBackStarted", "broughtBack"]);

    l.user(DOC, "by the user\n");
    let mut both = Vec::new();
    for n in 0..2 {
        l.at(n);
        both.push((l.listen().await, l.id().to_owned(), copy_head(&l)));
    }
    l.g.d
        .tt
        .push_all([calls(&[finish("one")]), calls(&[finish("two")])]);
    let (b, a) = (both.pop().expect("b"), both.pop().expect("a"));
    let (mut a_conn, mut b_conn) = (a.0, b.0);
    let (ra, rb) = tokio::join!(
        l.g.d.send(&mut a_conn, &a.1, "go"),
        l.g.d.send(&mut b_conn, &b.1, "go")
    );
    assert!(ra.get("result").is_some(), "{ra}");
    assert!(rb.get("result").is_some(), "{rb}");
    l.g.d.wait_idle(&a.1).await;
    l.g.d.wait_idle(&b.1).await;
    l.at(0);
    taken(&l, &a.2, &[], &[DOC], &[]);
    l.at(1);
    taken(&l, &b.2, &[], &[APP, DOC], &[]);
}

fn numbered(word: &str) -> String {
    (1..=20).map(|n| format!("{word} {n}\n")).collect()
}

/// T-CU-53, 51 f: no content in a note, a record or an event; a secret and an ignored file are nowhere, and the first is named.
#[tokio::test]
async fn t53_no_content_where_it_does_not_belong() {
    let l = L::world(
        "cu53",
        |repo| std::fs::write(repo.join(".gitignore"), "*.log\n").expect("write"),
        |_| {},
    )
    .await;
    l.done(&[m(UTIL)]).await;
    let asked = l.g.d.tt.model_requests().len();
    l.user(DOC, "MARK-DOC\n");
    l.user(NEW, "MARK-NEW\n");
    l.user(".env", "MARK-ENV\n");
    l.user("noise.log", "MARK-LOG\n");
    git(&l, &["rm", "-q", "--cached", "docs/notes.md"]);
    l.user(".gitignore", "*.log\ndocs/notes.md\n");
    l.user("docs/notes.md", "MARK-NOW\n");
    commit(&l, "ignored now");
    open(&l).await;
    let record = l.trecs("caughtUp").pop().expect("taken");
    assert_eq!(
        record["leftOut"],
        json!([{ "path": ".env", "reason": "secret" }])
    );
    assert_eq!(record["deleted"], json!(["docs/notes.md"]));
    let note = notes(&l, "caughtUp").pop().expect("the note");
    let hidden = "These changed too, but you can't see them: \".env\".";
    assert!(note.contains(hidden), "{note}");
    assert_eq!(in_copy(&l, NEW).as_deref(), Some("MARK-NEW\n"));
    for (path, bytes) in all_files(l.g.d.home()) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("MARK-"), "{}", path.display());
    }
    for (path, bytes) in all_files(&l.chat().clone) {
        let text = String::from_utf8_lossy(&bytes);
        for mark in ["MARK-ENV", "MARK-LOG", "MARK-NOW"] {
            assert!(!text.contains(mark), "{mark} in {}", path.display());
        }
    }
    let requests = l.g.d.tt.model_requests();
    assert_eq!(requests.len(), asked + 1, "the look asks no model");
    assert!(!texts(&requests[asked]).contains("MARK-"), "no content");
}

/// T-CU-55: whatever the reason, the task runs on the copy as it was, and once the cause is gone the next one takes everything in.
#[tokio::test]
async fn t55_the_chat_goes_on() {
    let l = L::new("cu55").await;
    let on = copy_head(&l);
    l.user(DOC, "by the user\n");
    let git_dir = l.g.w.repo.join(".git");
    for want in [
        "checkoutNotReady",
        "unsupportedChange",
        "lineEndings",
        "locked",
    ] {
        let mut open_file = None;
        match want {
            "checkoutNotReady" => {
                let head = git(&l, &["rev-parse", "HEAD"]);
                std::fs::write(git_dir.join("MERGE_HEAD"), format!("{head}\n")).expect("merge");
            }
            "unsupportedChange" => l.user(".gitmodules", "[submodule \"a\"]\n\tpath = a\n"),
            "lineEndings" => drop(git(&l, &["config", "core.autocrlf", "true"])),
            _ => {
                let mut options = std::fs::OpenOptions::new();
                let file = options.read(true).share_mode(0);
                open_file = Some(file.open(l.g.w.repo.join(DOC)).expect("lock"));
            }
        }
        let (seq, skips) = (l.last_seq(), l.trecs("catchUpSkipped").len());
        l.leave(&[m(UTIL)]).await;
        drop(open_file);
        let record = skipped(&l, want);
        assert_eq!(l.trecs("catchUpSkipped").len(), skips + 1, "{want}");
        assert_eq!(order(&l, seq)[..2], ["catchUpSkipped", "userMessage"]);
        let named = record.get("detail").is_some() || record.get("paths").is_some();
        assert_eq!(named, want != "lineEndings", "{record}");
        l.act_ok("discard").await;
        assert_eq!(copy_head(&l), on, "{want}");
        match want {
            "checkoutNotReady" => std::fs::remove_file(git_dir.join("MERGE_HEAD")).expect("over"),
            "unsupportedChange" => remove(&l, ".gitmodules"),
            "lineEndings" => drop(git(&l, &["config", "core.autocrlf", "false"])),
            _ => {}
        }
    }
    assert_eq!(notes(&l, "caughtUp"), [""; 0]);
    open(&l).await;
    taken(&l, &on, &[], &[DOC], &[]);
}

/// T-CU-56 a, b, f: a chat with none of the new records reads as before, and is caught up in one take or held back by its old hold.
#[tokio::test]
async fn t56_chats_from_before() {
    let l = L::new("cu56").await;
    l.done(&[m(UTIL)]).await;
    l.done(&[m("README.md")]).await;
    let on = copy_head(&l);
    let file =
        l.g.d
            .home()
            .join("chats")
            .join(l.id())
            .join("workspace.json");
    edits(&l);
    commit(&l, "months later");
    let (before, bytes) = (state(&l), std::fs::read(&file).expect("record"));
    let l = l.restart().await;
    assert_eq!(state(&l), before, "the start changes nothing");
    assert_eq!(std::fs::read(&file).ok(), Some(bytes));
    open(&l).await;
    taken(&l, &on, &[NEW], &[DOC], &[GONE]);

    let chat = here(&l);
    goes_to_new(&l, X);
    let l = l.restart().await;
    open(&l).await;
    elsewhere(&l, &chat);
    moves(&l).await;
}
