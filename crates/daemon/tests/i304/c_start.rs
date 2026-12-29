//! Start-up repair over the pipe: T-i304-40 h, i and 42, and T-i340-13.

use std::path::Path;

use serde_json::{Value, json};
use svapna_store::layout;

use crate::b_after::{OWN, START, ignore_own, told, unseen};
use crate::x::*;

/// Leaves the chat's messages for which `keep` holds, numbered anew.
fn renumbered(home: &Path, chat: &str, keep: impl Fn(&Value) -> bool) {
    let path = home.join("chats").join(chat).join("messages.jsonl");
    let mut last = 0;
    let text: String = jsonl(&path)
        .into_iter()
        .filter(|r| keep(r))
        .map(|mut r| {
            last += 1;
            r["seq"] = json!(last);
            format!("{r}\n")
        })
        .collect();
    std::fs::write(&path, text).expect("messages");
    set_meta_last_seq(home, chat, last);
}

fn is_note(r: &Value) -> bool {
    r["type"] == "harnessNote" && r["kind"] == "kept"
}

fn kept_ref(l: &L) -> Option<String> {
    let found = gout(&l.chat().clone, &["for-each-ref", "refs/svapna"]);
    (!found.is_empty()).then_some(found)
}

/// What a crash after `broughtBack` left: the choices of the press, and whether the event, the note and svapna's ref are there.
struct Left {
    row: &'static str,
    keep: fn(&str) -> &'static str,
    event: bool,
    note: bool,
    has_ref: bool,
}

const ONE_EACH: fn(&str) -> &'static str = |p| if p == APP { "mine" } else { "svapna" };

/// T-i304-40 h, i, T-i340-13: whichever of the event and the note was lost after `broughtBack` is added once, also when the ref is gone, and a ref left behind goes.
#[tokio::test]
async fn t40_events_after_a_crash() {
    let left = |row, keep, event, note, has_ref| Left {
        row,
        keep,
        event,
        note,
        has_ref,
    };
    for left in [
        left("h", ONE_EACH, false, false, true),
        left("i", ONE_EACH, false, true, true),
        left("i2", ONE_EACH, true, false, true),
        left("13a", ONE_EACH, false, false, false),
        left("13b", ONE_EACH, true, true, true),
        left("13c", |_| "mine", false, false, true),
        left("13e", |_| "svapna", false, false, false),
    ] {
        let (l, t1) = two(&format!("i40{}", left.row)).await;
        brings(&l, &choices(&l, left.keep), &[&t1]).await;
        let l = crash_after_brought(l, &left).await;
        assert_eq!(notes(&l).len(), usize::from(left.row != "13e"));
        if left.row == "13a" {
            let note = notes(&l).pop().expect("the note");
            l.done(&[a("notes.txt")]).await;
            assert_eq!(told(&l, &note), (1, true), "told before the message");
        }
        l.audit().await;
    }
}

/// T-i340-13 d: the same when the one kept file is one the agent can't see.
#[tokio::test]
async fn t13_d_only_a_hidden_file() {
    let l = L::new("i13d").await;
    let user = |l: &L| l.user(OWN, "by the user\n");
    let t1 = through_over(&l, &[wr(OWN, "by svapna\n")], user).await;
    ignore_own(&l);
    brings(&l, &mine(&l), &[&t1]).await;
    let left = Left {
        row: "13d",
        keep: |_| "mine",
        event: false,
        note: false,
        has_ref: true,
    };
    let l = crash_after_brought(l, &left).await;
    let want = format!("{START}{}", unseen(&format!("\"{OWN}\"")));
    assert_eq!(notes(&l), [want]);
    l.audit().await;
}

/// Cuts the home as `left` says and starts twice, with the row's checks.
async fn crash_after_brought(l: L, left: &Left) -> L {
    let row = left.row;
    if left.has_ref {
        let kept = word(&base(&l));
        gout(&l.chat().clone, &["update-ref", "refs/svapna/kept", &kept]);
    }
    let (snap, tasks, said) = (l.snap(), l.tasks(), notes(&l));
    let l = l
        .cut(|home, chat| {
            renumbered(home, chat, |r| {
                (left.event || r["type"] != "taskBroughtBack") && (left.note || !is_note(r))
            });
        })
        .await;
    assert_eq!(l.recs("taskBroughtBack").len(), 1, "{row}");
    assert_eq!(notes(&l), said, "{row}");
    assert_eq!((l.snap(), l.tasks()), (snap, tasks), "{row}");
    assert_eq!(kept_ref(&l), None, "{row}");
    let messages = l.messages();
    let l = l.restart().await;
    assert_eq!(l.messages(), messages, "{row}: a second start adds nothing");
    l
}

const OLD: &str = "2026-01-02T03:04:05.000Z";

fn meta(home: &Path, chat: &str) -> Value {
    let path = home.join("chats").join(chat).join("meta.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("meta")).expect("json")
}

/// T-i304-42: a press cut off after its write is finished before the next message is taken: the new task starts at the kept commit, told first, and the repair is no activity.
#[tokio::test]
async fn t42_repaired_before_a_new_task() {
    let (l, t1) = two("i42").await;
    let clone = l.chat().clone.clone();
    let own = layout::chat_dir(l.g.d.home(), &chat_id(&l)).join("workspace.index");
    let (tip, index) = (copy_head(&l), std::fs::read(&own).expect("own index"));
    brings(
        &l,
        &choices(&l, |p| if p == APP { "mine" } else { "svapna" }),
        &[&t1],
    )
    .await;
    let (kept, snap) = (word(&base(&l)), l.snap());
    gout(&clone, &["reset", "-q", "--hard", &tip]);
    gout(&clone, &["update-ref", "refs/svapna/kept", &kept]);
    let l = l
        .cut(|home, chat| {
            only_tasks(home, chat, |r| r["type"] != "broughtBack");
            renumbered(home, chat, |r| {
                r["type"] != "taskBroughtBack" && !is_note(r)
            });
            std::fs::write(
                home.join("chats").join(chat).join("workspace.index"),
                &index,
            )
            .expect("own index");
            let mut m = meta(home, chat);
            m["lastActivityAt"] = json!(OLD);
            let path = home.join("chats").join(chat).join("meta.json");
            std::fs::write(path, m.to_string()).expect("meta");
        })
        .await;
    assert_eq!(meta(l.g.d.home(), l.id())["lastActivityAt"], OLD);
    let t2 = l.done(&[a("notes.txt")]).await;
    assert_eq!(start_of(&l.g.d, l.id(), &t2), Some(json!(kept)));
    assert_eq!(in_copy(&l, APP).as_deref(), Some("mine\n"));
    assert_eq!(l.brought(), [vec![t1], vec![t2]]);
    assert_eq!(kept_ref(&l), None);
    let messages = l.messages();
    let note = messages.iter().rposition(is_note).expect("the note");
    let said = messages.iter().rposition(|r| r["type"] == "userMessage");
    assert!(Some(note) < said);
    assert_eq!(notes(&l).len(), 1);
    let mut after = l.snap().2;
    after.remove("notes.txt");
    assert_eq!(after, snap.2);
    l.audit().await;
}

fn chat_id(l: &L) -> svapna_store::ChatId {
    svapna_store::ChatId::parse(l.id()).expect("id")
}

/// T-i304-42: a bring-back begun before this change, whose record has none of the new fields, is repaired as before, with no note.
#[tokio::test]
async fn t42_an_old_record() {
    const NEW: [&str; 11] = [
        "done",
        "choices",
        "kept",
        "keptHidden",
        "keptDeleted",
        "replaced",
        "nothingWritten",
        "backupDir",
        "backupUntil",
        "keptCommit",
        "taskCommit",
    ];
    let l = L::new("i42o").await;
    let t1 = l.done(&[m(APP)]).await;
    let snap = l.snap();
    assert_eq!(l.trail(), ["bringBackStarted", "broughtBack"]);
    let l = l
        .cut(|home, chat| {
            let path = home.join("chats").join(chat).join("tasks.jsonl");
            let text: String = jsonl(&path)
                .into_iter()
                .filter(|r| r["type"] != "broughtBack")
                .map(|mut r| {
                    if r["type"] == "bringBackStarted" {
                        let fields = r.as_object_mut().expect("record");
                        fields.retain(|k, _| !NEW.contains(&k.as_str()));
                    }
                    format!("{r}\n")
                })
                .collect();
            std::fs::write(&path, text).expect("tasks");
            renumbered(home, chat, |r| r["type"] != "taskBroughtBack");
        })
        .await;
    assert_eq!(l.brought(), [vec![t1]]);
    assert_eq!(l.recs("taskBroughtBack").len(), 1);
    assert_eq!(notes(&l), Vec::<String>::new());
    assert_eq!(l.snap(), snap);
    l.audit().await;
}
