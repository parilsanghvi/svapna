//! `chat.moveBranch`: the move and the first look after it, every refusal, what the press brings in, and a crash in between: T-CU-16 to 21.

use std::time::Duration;

use serde_json::{Value, json};

use crate::x::*;

/// T-CU-16, 19 a: work committed on a new branch, then the press: the chat goes there and the next task has it all.
#[tokio::test]
async fn t16_a_new_branch_then_the_press() {
    let l = L::new("cu16").await;
    l.done(&[m(UTIL)]).await;
    let main = name(&here(&l));
    let tip = copy_head(&l);
    goes_to_new(&l, X);
    commit(&l, "svapna's work");
    l.user(DOC, "by the user\n");
    commit(&l, "mine");
    open(&l).await;
    open(&l).await;
    assert_eq!(l.recs("folderBranch").len(), 1, "one line for two messages");
    let file =
        l.g.d
            .home()
            .join("chats")
            .join(l.id())
            .join("workspace.json");
    let source = |file: &std::path::Path| -> Value {
        let text = std::fs::read_to_string(file).expect("record");
        serde_json::from_str::<Value>(&text).expect("json")["sourceBranch"].clone()
    };
    let (before, stored) = (l.snap(), source(&file));
    let asked = l.g.d.tt.model_requests().len();
    let r = moves(&l).await;
    assert!(r.get("bringBack").is_none(), "nothing waited: {r}");
    for list in [l.trecs("chatMoved"), l.recs("chatMoved")] {
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["branch"], X);
        assert_eq!(list[0]["headCommit"], here(&l)["headCommit"]);
    }
    let ws = workspace(&l).await;
    assert_eq!(ws["chatBranch"], here(&l), "{ws}");
    assert_eq!(source(&file), stored);
    assert_eq!((l.snap(), copy_head(&l)), (before, tip.clone()));
    assert_eq!(l.g.d.tt.model_requests().len(), asked, "no model call");

    l.done(&[m(APP)]).await;
    taken(&l, &tip, &[], &[DOC], &[]);
    let moved = l.recs("caughtUp").pop().expect("event")["moved"].clone();
    assert_eq!(moved["from"]["branch"], main.as_str(), "{moved}");
    assert_eq!(moved["to"]["branch"], X, "{moved}");
    let note = notes(&l, "caughtUp").pop().expect("the note");
    let end = format!("This chat moved from {main} to {X}.");
    assert!(note.ends_with(&end), "{note}");
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"), "its work goes into X");
    commit(&l, "more of svapna's work");
    let l = l.restart().await;
    assert_eq!(workspace(&l).await["chatBranch"]["branch"], X);
    goes_to(&l, &main);
    open(&l).await;
    let line = l.recs("folderBranch").pop().expect("a line");
    assert_eq!(line["branch"], main.as_str(), "{line}");
    assert_eq!(line["chatBranch"]["branch"], X, "{line}");
}

/// T-CU-19 b: a move to a branch with the same files is told once and draws no line.
#[tokio::test]
async fn t19_b_nothing_differs_there() {
    let l = L::new("cu19b").await;
    let main = name(&here(&l));
    let tip = copy_head(&l);
    goes_to_new(&l, X);
    moves(&l).await;
    open(&l).await;
    open(&l).await;
    let want = format!("{MARK}This chat moved from {main} to {X}.");
    assert_eq!(notes(&l, "caughtUp"), [want]);
    assert_eq!(l.recs("caughtUp"), Vec::<Value>::new());
    assert_eq!(copy_head(&l), tip);
}

/// A press that must be refused with `why` and change nothing.
async fn refused(l: &L, at: &Value, why: &str) -> Value {
    let before = state(l);
    let r = press(l, at).await;
    assert_eq!(code(&r), Some(-32602), "{r}");
    assert_eq!(reason(&r), Some(why), "{r}");
    assert_eq!(state(l), before, "{why}");
    r
}

/// T-CU-17 c to h: the refusals in their order; none stores, sends or writes anything.
#[tokio::test]
async fn t17_when_the_press_is_refused() {
    let l = L::new("cu17").await;
    let main = here(&l);
    goes_to_new(&l, X);
    let x = here(&l);
    goes_to_new(&l, "feature-y");
    l.leave(&[m(APP)]).await;
    let merge = l.g.w.repo.join(".git").join("MERGE_HEAD");
    let head = git(&l, &["rev-parse", "HEAD"]);
    std::fs::write(&merge, format!("{head}\n")).expect("merge");
    let r = refused(&l, &x, "checkoutNotReady").await;
    let detail = r["error"]["data"]["message"].as_str();
    assert!(detail.is_some_and(|d| d.contains("merge")), "{r}");
    std::fs::remove_file(&merge).expect("over");
    refused(&l, &x, "taskOpen").await;
    l.act_ok("discard").await;
    let r = refused(&l, &x, "branchChanged").await;
    assert_eq!(r["error"]["data"]["folderBranch"], here(&l), "{r}");
    git(&l, &["checkout", "-q", "--detach"]);
    let r = refused(&l, &x, "branchChanged").await;
    assert_eq!(r["error"]["data"]["folderBranch"], here(&l), "{r}");
    let c1 = here(&l);
    l.user(DOC, "by the user\n");
    commit(&l, "c2");
    let r = refused(&l, &c1, "branchChanged").await;
    assert_eq!(r["error"]["data"]["folderBranch"], here(&l), "{r}");
    git(&l, &["switch", "-q", "-c", "feature-z"]);
    refused(&l, &c1, "branchChanged").await;
    let none = json!({ "branch": null, "headCommit": null });
    let r = press(&l, &none).await;
    assert_eq!(code(&r), Some(-32602), "names no place: {r}");
    let now = here(&l);
    let mut old = now.clone();
    old["headCommit"] = main["headCommit"].clone();
    let r = press(&l, &old).await;
    assert_eq!(
        r["result"],
        json!({ "moved": true }),
        "only the name counts"
    );
    let moved = l.trecs("chatMoved").pop().expect("moved");
    assert_eq!(moved["headCommit"], now["headCommit"], "as read now");
}

/// T-CU-18 a, 14 k: finished work goes in on the new branch, after the move is stored.
#[tokio::test]
async fn t18_a_the_work_goes_in() {
    let l = L::new("cu18a").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    let seq = l.last_seq();
    let r = moves(&l).await;
    let want = json!({ "taskIds": [task], "broughtBack": true });
    assert_eq!(r["bringBack"], want, "{r}");
    assert_eq!(order(&l, seq), ["chatMoved", "taskBroughtBack"]);
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    assert_eq!(l.trecs("broughtBack")[0]["branch"], X);
    l.audit().await;
}

/// T-CU-18 b: another version of the file there is a clash, which the press doesn't decide.
#[tokio::test]
async fn t18_b_a_clash_on_the_new_branch() {
    let l = L::new("cu18b").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    l.user(APP, "x's version\n");
    commit(&l, "on x");
    let before = l.snap();
    let r = moves(&l).await;
    assert_eq!(r["bringBack"]["broughtBack"], false, "{r}");
    assert_eq!(r["bringBack"]["reason"], "clash", "{r}");
    assert_eq!(r["bringBack"]["taskIds"], json!([task]), "{r}");
    assert_eq!(l.snap(), before);
    let held = l.recs("taskBringBackHeld").pop().expect("held");
    assert_eq!(held["clashes"][0]["path"], APP, "{held}");
}

/// T-CU-18 c: a task closed with Close task waits for its own press, which then works on the new branch.
#[tokio::test]
async fn t18_c_closed_with_close_task() {
    let l = L::new("cu18c").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("close").await;
    let r = moves(&l).await;
    assert!(r.get("bringBack").is_none(), "{r}");
    assert_eq!(l.trail(), [""; 0]);
    let r = l.click().await;
    assert_eq!(r, json!({ "taskIds": [task], "broughtBack": true }));
}

/// T-CU-18 d: work whose file is critical by now gets a card, and nothing is written.
#[tokio::test]
async fn t18_d_a_card() {
    let l = L::new("cu18d").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    l.config(|c| c.critical_paths.push(APP.to_owned())).await;
    let before = l.snap();
    let r = moves(&l).await;
    let card = l.card();
    assert_eq!(r["bringBack"]["reviewCardId"], card["cardId"], "{r}");
    assert_eq!(words(&card["taskIds"]), [task]);
    assert_eq!(l.snap(), before);
    l.bring().await;
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
}

/// T-CU-18 e, f: with the folder back on the chat's branch the press moves nothing, brings the work in, and is no error with nothing to do.
#[tokio::test]
async fn t18_e_f_back_already() {
    let l = L::new("cu18e").await;
    let main = name(&here(&l));
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    let x = here(&l);
    l.act_ok("markDone").await;
    goes_to(&l, &main);
    let r = press(&l, &x).await;
    let brought = json!({ "taskIds": [task], "broughtBack": true });
    assert_eq!(r["result"], json!({ "moved": false, "bringBack": brought }));
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    let before = state(&l);
    let r = press(&l, &x).await;
    assert_eq!(r["result"], json!({ "moved": false }), "{r}");
    assert_eq!(state(&l), before);
    assert_eq!(l.trecs("chatMoved"), Vec::<Value>::new());
}

/// A chat of `main` with a finished task held on X, where the folder is; answers the task.
async fn held_on_x(label: &str) -> (L, String) {
    let l = L::new(label).await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    assert_eq!(l.trail(), ["held otherBranch"]);
    (l, task)
}

/// T-CU-18 h: a bring-back that fails after the move is no error: the chat is moved, and its work waits for its own button.
#[tokio::test]
async fn t18_h_the_bring_back_fails() {
    let (l, task) = held_on_x("cu18h").await;
    let before = l.snap();
    let broken = NoBackups::new(&l);
    let r = press(&l, &here(&l)).await;
    drop(broken);
    assert_eq!(r["result"], json!({ "moved": true }), "{r}");
    for list in [l.trecs("chatMoved"), l.recs("chatMoved")] {
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["branch"], X);
    }
    assert_eq!(workspace(&l).await["chatBranch"], here(&l));
    assert_eq!(l.snap(), before, "the folder");
    assert!(l.brought().is_empty(), "the work waits");
    let r = l.click().await;
    assert_eq!(r, json!({ "taskIds": [task], "broughtBack": true }));
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
}

/// T-CU-18 i: the same when the copy turns out to be damaged, which the app is told.
#[tokio::test]
async fn t18_i_the_copy_is_damaged() {
    let (l, _) = held_on_x("cu18i").await;
    let before = l.snap();
    let git = l.chat().clone.join(".git");
    std::fs::rename(&git, git.with_file_name("git-away")).expect("away");
    let mut c = l.listen().await;
    while c.next_note(Duration::from_millis(500)).await.is_some() {}
    let r = press(&l, &here(&l)).await;
    assert_eq!(r["result"], json!({ "moved": true }), "{r}");
    assert_eq!(l.trecs("chatMoved").len(), 1);
    loop {
        let note = c.next_note(Duration::from_secs(60)).await;
        let note = note.expect("the damaged copy is announced");
        let ours = note["method"] == "chat.workspace" && note["params"]["chatId"] == l.id();
        if ours && note["params"]["state"] == "damaged" {
            break;
        }
    }
    assert_eq!(l.snap(), before, "the folder");
}

/// T-CU-18 j: with the folder back on the chat's branch nothing is moved, so a bring-back that fails is an error.
#[tokio::test]
async fn t18_j_nothing_moved_and_it_fails() {
    let l = L::new("cu18j").await;
    let main = name(&here(&l));
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    let x = here(&l);
    l.act_ok("markDone").await;
    goes_to(&l, &main);
    let before = l.snap();
    let broken = NoBackups::new(&l);
    let r = press(&l, &x).await;
    drop(broken);
    assert_eq!(code(&r), Some(-32603), "{r}");
    assert_eq!(l.trecs("chatMoved"), Vec::<Value>::new());
    assert_eq!(l.snap(), before, "the folder");
    let r = press(&l, &x).await;
    let brought = json!({ "taskIds": [task], "broughtBack": true });
    assert_eq!(r["result"], json!({ "moved": false, "bringBack": brought }));
}

/// T-CU-20 b, c: a move whose event or whose bring-back a crash cut off is there after the start, once, and the next message brings the work in.
#[tokio::test]
async fn t20_a_crash_during_a_move() {
    for event in [false, true] {
        let l = L::new(if event { "cu20c" } else { "cu20b" }).await;
        let task = l.leave(&[m(APP)]).await;
        goes_to_new(&l, X);
        l.act_ok("markDone").await;
        let broken = NoBackups::new(&l);
        let r = press(&l, &here(&l)).await;
        assert_eq!(r["result"], json!({ "moved": true }), "{r}");
        drop(broken);
        assert_eq!(l.trecs("chatMoved").len(), 1, "it moved all the same");
        let l = l
            .cut(|home, chat| {
                keep_messages(home, chat, |r| event || r["type"] != "chatMoved");
            })
            .await;
        assert_eq!(l.recs("chatMoved").len(), 1, "event {event}");
        assert_eq!(l.text(APP).as_deref(), Some("v1\n"));
        open(&l).await;
        assert_eq!(l.brought(), [[task]], "event {event}");
        assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
        assert_eq!(l.trecs("chatMoved").len(), 1);
        assert_eq!(l.recs("chatMoved").len(), 1);
    }
}

/// T-CU-21: tasks, a Bring back now and restarts with the folder on another branch never move the chat, and no tool names a move.
#[tokio::test]
async fn t21_nothing_but_a_press_moves_a_chat() {
    let mut l = L::new("cu21").await;
    l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    for n in 0..3 {
        l.done(&[a(&format!("src/{n}.txt"))]).await;
        assert_eq!(l.click().await["broughtBack"], false);
        if n == 1 {
            l = l.restart().await;
        }
    }
    assert_eq!(l.brought(), Vec::<Vec<String>>::new());
    assert_eq!(l.trecs("chatMoved"), Vec::<Value>::new());
    for req in l.g.d.tt.model_requests() {
        let tools = req.body["tools"].to_string().to_lowercase();
        assert!(!tools.contains("movebranch") && !tools.contains("move_branch"));
    }
}
