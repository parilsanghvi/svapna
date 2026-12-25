//! The folder on another branch than the chat's: the line and the note, finished work that is held, and what goes in once the folder is back: T-CU-09 to 11, 14 and 15.

use serde_json::{Value, json};

use crate::x::*;

/// A chat whose first task was brought back, and the branch it belongs to.
async fn done1(label: &str) -> (L, Value) {
    let l = L::new(label).await;
    l.done(&[m(UTIL)]).await;
    commit(&l, "svapna's work");
    let chat = json!({ "branch": here(&l)["branch"], "headCommit": here(&l)["headCommit"] });
    (l, chat)
}

fn lines(l: &L) -> (usize, usize) {
    let told = notes(l, "folderBranch").len();
    assert_eq!(l.trecs("folderBranch").len(), l.recs("folderBranch").len());
    (l.recs("folderBranch").len(), told)
}

/// T-CU-09 a, b, d, 10: one line and one note for each move, the note's words, and nothing taken in meanwhile.
#[tokio::test]
async fn t09_one_line_and_one_note() {
    let (l, _) = done1("cu09").await;
    let main = name(&here(&l));
    let tip = copy_head(&l);
    goes_to_new(&l, X);
    l.user(DOC, "by the user\n");
    let (seq, asked) = (l.last_seq(), l.g.d.tt.model_requests().len());
    open(&l).await;
    let line = l.recs("folderBranch").pop().expect("the line");
    assert_eq!(line["branch"], X);
    assert_eq!(line["chatBranch"]["branch"], main.as_str(), "{line}");
    assert_eq!(line["chatBranchGone"], false, "{line}");
    assert_eq!(
        order(&l, seq)[..3],
        ["folderBranch", "folderBranch", "userMessage"]
    );
    let note = notes(&l, "folderBranch").pop().expect("the note");
    let (start, rest) = note.split_once(" as it was at ").expect("the time");
    assert_eq!(
        start,
        format!("{MARK}The user's folder is on {X} now. Your copy still holds {main}")
    );
    let end = format!(
        "If the task seems meant for {X}, tell the user they can press 'Move this chat to {X}'. You can't move it."
    );
    assert!(rest.ends_with(&end), "{note}");
    let first = contents(&l.g.d.tt.model_requests()[asked]);
    let at = first.iter().position(|(_, text)| *text == note);
    let at = at.expect("the note is in the first request");
    assert_eq!(first[at + 1], ("user".to_owned(), "go".to_owned()));
    assert_eq!(lines(&l), (1, 1));
    assert_eq!(copy_head(&l), tip, "nothing taken in");

    let l = l.restart().await;
    commit(&l, "on the other branch");
    open(&l).await;
    assert_eq!(
        lines(&l),
        (1, 1),
        "still on it, after a restart and a commit"
    );
    goes_to(&l, &main);
    l.user(DOC, "on the chat's branch\n");
    open(&l).await;
    taken(&l, &tip, &[], &[DOC], &[]);
    git(&l, &["checkout", "-q", DOC]);
    goes_to(&l, X);
    open(&l).await;
    assert_eq!(lines(&l), (2, 2), "there again");
}

/// T-CU-09 f, g, 11 a, 15: finished work is held for the branch at each close, the hold is the line, and back on it all of it goes in at one message.
#[tokio::test]
async fn t15_several_tasks_finished_away() {
    let (l, chat) = done1("cu15").await;
    let t1 = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    let before = l.snap();
    l.closing(vec![calls(&[finish("did it")])]).await;
    held_b(&l, &[&t1], &chat);
    let t2 = l.done(&[m("README.md")]).await;
    assert_eq!(lines(&l), (0, 1), "the hold is the line");
    let dropped = l.leave(&[a("src/dropped.txt")]).await;
    l.act_ok("discard").await;
    let t3 = l.marked(&[a("src/three.txt")]).await;
    assert_eq!(l.snap(), before, "nothing goes in");
    assert_eq!(lines(&l), (0, 1), "told once");
    goes_to(&l, &name(&chat));
    l.user(DOC, "by the user\n");
    let tip = copy_head(&l);
    let seq = l.last_seq();
    let next = open(&l).await;
    let brought = l.brought().pop().expect("brought in");
    assert_eq!(brought, [t1, t2, t3]);
    assert!(!brought.contains(&dropped));
    let base = taken(&l, &tip, &[], &[DOC], &[]);
    assert_eq!(start_commit(&l, &next), base);
    let types = order(&l, seq);
    assert_eq!(types[0], "taskBroughtBack", "{types:?}");
    assert_eq!(types[1..4], ["caughtUp", "caughtUp", "userMessage"]);
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    assert_eq!(l.text("src/three.txt").as_deref(), Some("new\n"));
    assert_eq!(l.text("src/dropped.txt"), None);
    l.audit().await;
}

/// T-CU-11 b, c: Mark done and Bring back now answer `otherBranch`, and a second press says nothing new.
#[tokio::test]
async fn t11_b_c_mark_done_and_the_press() {
    let (l, chat) = done1("cu11").await;
    let t1 = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    let before = l.snap();
    l.act_ok("markDone").await;
    held_b(&l, &[&t1], &chat);
    for _ in 0..2 {
        let r = l.click().await;
        assert_eq!(r["broughtBack"], false, "{r}");
        assert_eq!(r["reason"], "otherBranch", "{r}");
    }
    assert_eq!(l.recs("taskBringBackHeld").len(), 1, "told once");
    let ws = workspace(&l).await;
    assert_eq!(ws["folderBranch"], here(&l), "{ws}");
    assert_eq!(ws["chatBranch"]["branch"], chat["branch"], "{ws}");
    git(&l, &["branch", "-q", "-D", &name(&chat)]);
    assert_eq!(l.click().await["reason"], "otherBranch");
    let last = l.recs("taskBringBackHeld");
    assert_eq!(last.len(), 2, "the chat's branch is gone, which is new");
    assert_eq!(last[1]["chatBranchGone"], true, "{}", last[1]);
    assert_eq!(l.snap(), before);
}

/// T-CU-11 c, 14 c: a task closed with Close task and pressed on another branch waits for its press there too.
#[tokio::test]
async fn t14_c_closed_with_close_task() {
    let (l, chat) = done1("cu14c").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("close").await;
    assert_eq!(l.click().await["reason"], "otherBranch");
    held_b(&l, &[&task], &chat);
    goes_to(&l, &name(&chat));
    l.user(DOC, "by the user\n");
    open(&l).await;
    skipped(&l, "waiting");
    assert_eq!(l.trecs("bringBackHeld").len(), 1, "not tried");
    assert_eq!(l.text(APP).as_deref(), Some("v1\n"));
    assert_eq!(l.click().await["broughtBack"], true);
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
}

/// T-CU-11 d, 14 d: a card answered on another branch stays answered, and its work goes in at the next message on the chat's branch.
#[tokio::test]
async fn t14_d_answered_on_another_branch() {
    let (l, chat) = done1("cu14d").await;
    let task = l.leave(&[m(LOGIN)]).await;
    goes_to_new(&l, X);
    l.closing(vec![calls(&[finish("did it")])]).await;
    assert_eq!(
        l.trail(),
        ["bringBackStarted", "broughtBack"],
        "a card first"
    );
    let r = l.bring().await;
    assert_eq!(r["broughtBack"], false, "{r}");
    assert_eq!(r["reason"], "otherBranch", "{r}");
    held_b(&l, &[&task], &chat);
    goes_to(&l, &name(&chat));
    open(&l).await;
    assert_eq!(l.brought().pop(), Some(vec![task]));
    assert_eq!(l.cards().len(), 1, "no second card");
    assert_eq!(l.text(LOGIN).as_deref(), Some("v2\n"));
    l.audit().await;
}

/// T-CU-14 b, i: held work that clashes is tried once; then the hold is the clash and nothing tries it again.
#[tokio::test]
async fn t14_b_a_clash_is_tried_once() {
    let (l, chat) = done1("cu14b").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    held_b(&l, &[&task], &chat);
    goes_to(&l, &name(&chat));
    l.user(APP, "mine\n");
    for _ in 0..2 {
        open(&l).await;
        let trail = l.trail();
        assert_eq!(trail[2..], ["held otherBranch", "held clash"], "{trail:?}");
        skipped(&l, "waiting");
        assert_eq!(l.text(APP).as_deref(), Some("mine\n"));
    }
    assert_eq!(l.trecs("catchUpSkipped").len(), 1);
}

/// T-CU-14 e: work whose file needs a review by now gets a card, and nothing is written.
#[tokio::test]
async fn t14_e_a_critical_path_by_now() {
    let (l, chat) = done1("cu14e").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    held_b(&l, &[&task], &chat);
    l.config(|c| c.critical_paths.push(APP.to_owned())).await;
    goes_to(&l, &name(&chat));
    let before = l.snap();
    open(&l).await;
    assert_eq!(l.snap(), before, "nothing is written");
    assert_eq!(words(&l.card()["taskIds"]), [task]);
    l.bring().await;
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    l.audit().await;
}

/// T-CU-14 g, h: not tried in a merge, nor by a message that continues an open task.
#[tokio::test]
async fn t14_g_h_not_yet() {
    let (l, chat) = done1("cu14g").await;
    let task = l.leave(&[m(APP)]).await;
    goes_to_new(&l, X);
    l.act_ok("markDone").await;
    l.leave(&[a("src/two.txt")]).await;
    goes_to(&l, &name(&chat));
    l.leave(&[a("src/more.txt")]).await;
    assert_eq!(
        l.trail().last().map(String::as_str),
        Some("held otherBranch")
    );
    l.act_ok("discard").await;
    let merge = l.g.w.repo.join(".git").join("MERGE_HEAD");
    let head = git(&l, &["rev-parse", "HEAD"]);
    std::fs::write(&merge, format!("{head}\n")).expect("merge");
    open(&l).await;
    skipped(&l, "checkoutNotReady");
    assert_eq!(
        l.trail().last().map(String::as_str),
        Some("held otherBranch")
    );
    std::fs::remove_file(&merge).expect("over");
    open(&l).await;
    assert_eq!(l.brought().pop(), Some(vec![task]));
}
