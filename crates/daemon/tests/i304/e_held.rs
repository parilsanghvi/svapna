//! A finished task whose own bring-back fails is held with its line: T-POL0-01 to 08.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_store::layout;

use crate::flog::{Cut, Fail, Flog, HELD, START};
use crate::x::*;

const QUIET: Duration = Duration::from_millis(300);
const NEW: &str = "src/new.txt";
const HOOK: &str = ".husky/pre-commit";
/// The daemon's log line, live and from the start-up repair.
const SAID: &str = "could not be brought back";

/// T1's change: one file edited, one added, one deleted.
fn parts() -> [Value; 3] {
    [m(APP), a(NEW), sh("rm src/util.rs")]
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Cause {
    Backup,
    Start,
    Git,
}

/// BLOCK: no bring-back can begin until this is dropped, which is FREE.
struct Block {
    _files: Option<Flog>,
    _backups: Option<NoBackups>,
    _tree: Arc<Mutex<Option<Aside>>>,
}

impl Block {
    fn on(l: &L, cause: Cause) -> Self {
        let tree = Arc::new(Mutex::new(None));
        let home = l.g.d.home();
        let files = match cause {
            Cause::Backup => None,
            Cause::Start => Some(Flog::on(home, &[Fail::Flush(START)])),
            Cause::Git => {
                let (clone, gone) = (l.chat().clone.clone(), tree.clone());
                Some(once_finished(l, move || {
                    *gone.lock().expect("lock") = Some(Aside::tree(&clone, "HEAD"));
                }))
            }
        };
        Self {
            _files: files,
            _backups: (cause == Cause::Backup).then(|| NoBackups::new(l)),
            _tree: tree,
        }
    }
}

/// Runs `then` once the task's commit is made and its end stored, before its bring-back.
fn once_finished(l: &L, then: impl FnOnce() + Send + 'static) -> Flog {
    let mut then = Some(then);
    Flog::with(l.g.d.home(), &[], move |entry| {
        if entry == "append finished"
            && let Some(then) = then.take()
        {
            then();
        }
    })
}

/// Closes the chat's task as done, by `finish_task` or by Mark done; answers its id.
async fn close(l: &L, parts: &[Value], by_user: bool) -> String {
    if by_user {
        l.act_ok("markDone").await;
    } else {
        let mut turn = parts.to_vec();
        turn.push(finish("did it"));
        let ev = l.run(vec![calls(&turn)]).await;
        assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
    }
    let task = l.g.task_id(l.chat());
    l.finished(&task);
    task
}

/// A chat whose T1 is held as `applyFailed` for `cause`, which still lasts.
async fn held(label: &str, cause: Cause) -> (L, String, Block) {
    let l = L::new(label).await;
    let block = Block::on(&l, cause);
    let task = close(&l, &parts(), false).await;
    l.settled(&task).await;
    assert_eq!(l.trail(), ["held applyFailed"]);
    (l, task, block)
}

fn said(l: &L) -> usize {
    let lines = diagnosed(l.chat());
    lines.iter().filter(|line| line.contains(SAID)).count()
}

/// Nothing of a bring-back is left, and the private copy is at the last task's commit.
#[track_caller]
fn copy_as_it_was(l: &L, task: &str) {
    let dir = layout::backups_dir(l.g.d.home());
    let left = std::fs::read_dir(&dir).map_or(0, Iterator::count);
    assert_eq!(left, 0, "a backup folder");
    let clone = &l.chat().clone;
    assert_eq!(gout(clone, &["for-each-ref", "refs/svapna"]), "");
    assert_eq!(gout(clone, &["status", "--porcelain"]), "");
    assert_eq!(json!(copy_head(l)), l.finished(task)["commit"]);
}

/// The next `taskBringBackHeld` a window gets, and whether the task's end came before it.
async fn next_held(c: &mut Client, l: &L) -> (Value, bool) {
    let mut ended = false;
    loop {
        let next = c.chat_event(l.id(), Duration::from_secs(10)).await;
        let event = next.expect("the hold")["event"].clone();
        match event["type"].as_str() {
            Some("taskFinished") => ended = true,
            Some("taskBringBackHeld") => return (event, ended),
            _ => {}
        }
    }
}

/// How many of the chat's events are of `kind`, for a window that opens it now.
async fn replayed(l: &L, kind: &str) -> usize {
    let mut c = l.listen_after(0).await;
    let mut found = 0;
    while let Some(next) = c.chat_event(l.id(), QUIET).await {
        found += usize::from(next["event"]["type"] == kind);
    }
    found
}

#[track_caller]
fn refused(r: &Value) {
    assert_eq!(code(r), Some(-32603), "{r}");
}

/// A press that brings in `tasks`; a second one has nothing to do.
async fn press_brings(l: &L, tasks: &[&String]) {
    let r = l.click().await;
    assert_eq!(r, json!({ "taskIds": tasks, "broughtBack": true }));
    assert_eq!(l.trail().last().map(String::as_str), Some("broughtBack"));
    let r = l.act("bringBack").await;
    assert_eq!(reason(&r), Some("noTaskToBringBack"), "{r}");
}

#[track_caller]
fn has_t1(l: &L) {
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    assert_eq!(l.text(NEW).as_deref(), Some("new\n"));
    assert_eq!(l.text(UTIL), None);
}

/// T-POL0-01: each cause at the end of a `finish_task`: one hold with the change's paths, told to each window after the task's end, and nothing written.
#[tokio::test]
async fn t01_after_finish_task() {
    held_for_each(&[Cause::Backup, Cause::Start, Cause::Git], false).await;
}

/// T-POL0-01: the same after Mark done, whose own answer is a success.
#[tokio::test]
async fn t01_after_mark_done() {
    held_for_each(&[Cause::Backup, Cause::Start], true).await;
}

async fn held_for_each(causes: &[Cause], by_user: bool) {
    for &cause in causes {
        let row = format!("{cause:?} {by_user}");
        let l = L::new(&format!("h01{cause:?}{by_user}")).await;
        if by_user {
            l.leave(&parts()).await;
        }
        let snap = l.snap();
        let mut windows = [l.listen().await, l.listen().await];
        let block = Block::on(&l, cause);
        let task = close(&l, &parts(), by_user).await;
        let paths = if cause == Cause::Git {
            json!([])
        } else {
            json!([APP, NEW, UTIL])
        };
        for c in &mut windows {
            let (event, ended) = next_held(c, &l).await;
            assert!(ended, "{row}: the task's end comes first");
            assert_eq!(
                event,
                json!({
                    "type": "taskBringBackHeld", "taskIds": [task],
                    "reason": "applyFailed", "paths": paths,
                }),
                "{row}"
            );
            while let Some(more) = c.chat_event(l.id(), QUIET).await {
                assert_ne!(more["event"]["type"], "taskBringBackHeld", "{row}: twice");
            }
        }
        assert_eq!(l.trail(), ["held applyFailed"], "{row}");
        let last = l.tasks().pop().expect("a record");
        assert_eq!(last["type"], HELD, "{row}: {last}");
        assert_eq!(last["taskIds"], json!([task]), "{row}");
        assert_eq!(last["paths"], paths, "{row}");
        assert_eq!(said(&l), 1, "{row}: {:#?}", diagnosed(l.chat()));
        assert_eq!(l.snap(), snap, "{row}: the folder");
        drop(block);
        copy_as_it_was(&l, &task);
        press_brings(&l, &[&task]).await;
        has_t1(&l);
        l.audit().await;
    }
}

/// T-POL0-01 control: the same closes with nothing in the way go in, with no hold.
#[tokio::test]
async fn t01_control() {
    for by_user in [false, true] {
        let l = L::new(if by_user { "h01cu" } else { "h01ca" }).await;
        if by_user {
            l.leave(&parts()).await;
        }
        let task = close(&l, &parts(), by_user).await;
        l.settled(&task).await;
        assert_eq!(l.trail(), ["bringBackStarted", "broughtBack"]);
        assert_eq!(l.recs("taskBringBackHeld"), Vec::<Value>::new());
        assert_eq!(said(&l), 0);
        has_t1(&l);
        l.audit().await;
    }
}

/// T-POL0-02: no start brings the held task in or stores anything, the cause gone or not, and a window that opens the chat gets the hold once.
#[tokio::test]
async fn t02_after_a_restart() {
    let (mut l, task, block) = held("h02", Cause::Backup).await;
    let before = (l.snap(), l.tasks(), l.messages());
    let asked = l.g.d.tt.model_requests().len();
    let mut block = Some(block);
    for start in 1..=3 {
        if start == 3 {
            block = None;
        }
        l = l.restart().await;
        let now = (l.snap(), l.tasks(), l.messages());
        assert_eq!(now, before, "start {start}");
        assert_eq!(l.g.d.tt.model_requests().len(), asked, "start {start}");
        assert_eq!(replayed(&l, "taskBringBackHeld").await, 1, "start {start}");
    }
    drop(block);
    press_brings(&l, &[&task]).await;
    l.audit().await;
}

/// T-POL0-02 row (P2.8 R1.3): a hold stored just before the daemon ended is sent once by the next start.
#[tokio::test]
async fn t02_the_event_was_lost() {
    let (l, task, _block) = held("h02e", Cause::Backup).await;
    let tasks = l.tasks();
    let l = l
        .cut(|home, chat| keep_messages(home, chat, |r| r["type"] != "taskBringBackHeld"))
        .await;
    let sent = l.recs("taskBringBackHeld");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["taskIds"], json!([task]));
    assert_eq!(sent[0]["reason"], "applyFailed");
    assert_eq!(sent[0]["paths"], json!([APP, NEW, UTIL]));
    let messages = l.messages();
    let l = l.restart().await;
    assert_eq!((l.tasks(), l.messages()), (tasks, messages), "once");
    l.audit().await;
}

/// T-POL0-03: a press answers with the error while the cause lasts, storing and sending nothing, and brings the task in after it.
#[tokio::test]
async fn t03_the_press() {
    let (l, task, block) = held("h03", Cause::Backup).await;
    let before = state(&l);
    let mut windows = [l.listen().await, l.listen().await];
    for _ in 0..2 {
        refused(&l.act("bringBack").await);
        assert_eq!(state(&l), before);
    }
    for c in &mut windows {
        assert!(c.quiet(l.id(), QUIET).await, "an event");
    }
    drop(block);
    press_brings(&l, &[&task]).await;
    has_t1(&l);
    assert_eq!(
        l.trail(),
        ["held applyFailed", "bringBackStarted", "broughtBack"]
    );
    l.audit().await;
}

/// T-POL0-03 row: the user's edit since then is a clash, as for any press, and stays.
#[tokio::test]
async fn t03_the_user_edited() {
    let (l, task, block) = held("h03u", Cause::Backup).await;
    drop(block);
    l.user(APP, "mine\n");
    let snap = l.snap();
    let r = l.click().await;
    assert_eq!(
        r,
        json!({ "taskIds": [task], "broughtBack": false, "reason": "clash" })
    );
    assert_eq!(l.snap(), snap);
    assert_eq!(l.trail(), ["held applyFailed", "held clash"]);
    l.audit().await;
}

/// T-POL0-04: the next finished task waits behind the held one, the cause gone or not, and one press brings both in.
#[tokio::test]
async fn t04_the_next_task() {
    for lasts in [false, true] {
        let (l, t1, block) = held(if lasts { "h04b" } else { "h04a" }, Cause::Backup).await;
        let mut block = Some(block);
        if !lasts {
            block = None;
        }
        let snap = l.snap();
        let t2 = l.done(&[m(README)]).await;
        let trail = ["held applyFailed", "held earlierNotBroughtBack"];
        assert_eq!(l.trail(), trail, "{lasts}");
        assert_eq!(l.trecs(HELD)[1]["taskIds"], json!([t2]), "{lasts}");
        assert_eq!(l.snap(), snap, "{lasts}");
        drop(block);
        press_brings(&l, &[&t1, &t2]).await;
        has_t1(&l);
        assert_eq!(l.text(README).as_deref(), Some("v2\n"));
        l.audit().await;
    }
}

/// T-POL0-05 a: a press on an abandoned task answers with the error and holds nothing.
#[tokio::test]
async fn t05_a_press_holds_nothing() {
    let l = L::new("h05a").await;
    let task = l.abandoned(&parts()).await;
    let block = Block::on(&l, Cause::Backup);
    let before = state(&l);
    let mut c = l.listen().await;
    refused(&l.act("bringBack").await);
    assert_eq!(state(&l), before);
    assert!(c.quiet(l.id(), QUIET).await, "an event");
    assert_eq!(l.trail(), Vec::<String>::new());
    drop(block);
    press_brings(&l, &[&task]).await;
    has_t1(&l);
    l.audit().await;
}

/// T-POL0-05 b, 06: an answer that fails holds nothing; the start-up repair of it does, once, and then only a press brings the task in, with the answer's consent.
#[tokio::test]
async fn t06_the_repair_of_an_answer() {
    let l = L::new("h06").await.and_chat().await;
    let task = l.done(&[a(HOOK), m(APP)]).await;
    let card = l.card();
    assert_eq!(card["riskyPaths"], json!([HOOK]));
    let snap = l.snap();
    let block = Block::on(&l, Cause::Backup);
    refused(&l.answer(&id(&card), "bringBack", Some(&["diff"])).await);
    assert_eq!(l.trail(), ["answered broughtBack"]);
    assert_eq!(l.recs("taskBringBackHeld"), Vec::<Value>::new());

    let of_the_answer = said(&l);
    let l = l.restart().await;
    let trail = ["answered broughtBack", "held applyFailed"];
    assert_eq!(l.trail(), trail);
    let held = l.trecs(HELD).pop().expect("the hold");
    assert_eq!(held["taskIds"], json!([task]));
    assert_eq!(held["paths"], json!([HOOK, APP]));
    let sent = l.recs("taskBringBackHeld");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["paths"], json!([HOOK, APP]));
    assert_eq!(replayed(&l, "taskBringBackHeld").await, 1);
    assert_eq!(said(&l), of_the_answer + 1, "{:#?}", diagnosed(l.chat()));
    assert_eq!(l.snap(), snap);
    l.at(1);
    l.leave(&[m(README)]).await;
    l.at(0);

    let before = (l.snap(), l.tasks(), l.messages());
    let l = l.restart().await;
    assert_eq!((l.snap(), l.tasks(), l.messages()), before, "still blocked");
    drop(block);
    let l = l.restart().await;
    assert_eq!((l.snap(), l.tasks(), l.messages()), before, "free");
    copy_as_it_was(&l, &task);
    press_brings(&l, &[&task]).await;
    assert_eq!(l.cards().len(), 1, "no new card");
    assert_eq!(l.text(HOOK).as_deref(), Some("new\n"));
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    l.audit().await;
}

/// T-POL0-07: a private copy found damaged or gone has its own notice and no held line, at the end of a task and in the repair of an answer.
#[tokio::test]
async fn t07_a_damaged_copy() {
    for row in ["shallow", "gone", "repair"] {
        let l = L::new(&format!("h07{row}")).await;
        let clone = l.chat().clone.clone();
        let gone: Arc<Mutex<Option<Aside>>> = Arc::default();
        let snap = l.snap();
        let l = if row == "repair" {
            l.done(&[a(HOOK)]).await;
            let block = Block::on(&l, Cause::Backup);
            refused(&l.answer(&id(&l.card()), "bringBack", Some(&["diff"])).await);
            l.cut(|_, _| {
                drop(block);
                std::fs::write(clone.join(".git/shallow"), "").expect("shallow");
            })
            .await
        } else {
            let mut c = l.listen().await;
            let of_hook = gone.clone();
            let log = once_finished(&l, move || {
                if row == "gone" {
                    *of_hook.lock().expect("lock") = Some(Aside::new(clone));
                } else {
                    std::fs::write(clone.join(".git/shallow"), "").expect("shallow");
                }
            });
            close(&l, &parts(), false).await;
            eventually("the log line", || said(&l) == 1).await;
            drop(log);
            while let Some(next) = c.chat_event(l.id(), QUIET).await {
                assert_ne!(next["event"]["type"], "taskBringBackHeld", "{row}");
            }
            l
        };
        let check = |l: &L, when: &str| {
            assert_eq!(ws_state(&l.g.d, l.id()), "damaged", "{row}, {when}");
            assert_eq!(l.trecs(HELD), Vec::<Value>::new(), "{row}, {when}");
            let sent = l.recs("taskBringBackHeld");
            assert_eq!(sent, Vec::<Value>::new(), "{row}, {when}");
            assert_eq!(l.snap(), snap, "{row}, {when}: the folder");
        };
        check(&l, "live");
        check(&l.restart().await, "after a start");
    }
}

/// T-POL0-08 a: when the hold can't be stored either, the log is all there is, the daemon goes on, and a press works later.
#[tokio::test]
async fn t08_a_nothing_can_be_stored() {
    let l = L::new("h08a").await;
    let snap = l.snap();
    let mut c = l.listen().await;
    let fails = [Fail::Flush(START), Fail::Write(HELD, Cut::Nothing)];
    let log = Flog::on(l.g.d.home(), &fails);
    let task = close(&l, &parts(), false).await;
    eventually("the log line", || said(&l) == 1).await;
    drop(log);
    while let Some(next) = c.chat_event(l.id(), QUIET).await {
        assert_ne!(next["event"]["type"], "taskBringBackHeld");
    }
    assert_eq!(l.trail(), Vec::<String>::new());
    assert_eq!(l.snap(), snap);
    copy_as_it_was(&l, &task);
    press_brings(&l, &[&task]).await;
    has_t1(&l);
    l.audit().await;
}

/// T-POL0-08 b (i340 FS3): a bring-back that already ended in a hold isn't held twice.
#[tokio::test]
async fn t08_b_one_hold() {
    let l = L::new("h08b").await;
    let snap = l.snap();
    let mut c = l.listen().await;
    let log = Flog::on(l.g.d.home(), &[Fail::Flush(START), Fail::Back]);
    let task = close(&l, &parts(), false).await;
    l.settled(&task).await;
    let (event, _) = next_held(&mut c, &l).await;
    drop(log);
    assert_eq!(event["reason"], "applyFailed", "{event}");
    assert!(c.quiet(l.id(), QUIET).await, "one event");
    assert_eq!(l.trail(), ["bringBackStarted", "held applyFailed"]);
    assert_eq!(l.recs("taskBringBackHeld").len(), 1);
    assert_eq!(l.snap(), snap);
    copy_as_it_was(&l, &task);
    press_brings(&l, &[&task]).await;
    l.audit().await;
}
