//! Start-up repair over the pipe: T-i304-40 h, i and 42.

use std::path::Path;

use serde_json::{Value, json};
use svapna_store::layout;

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

/// T-i304-40 h, i: whichever of the event and the note was lost after `broughtBack` is added once.
#[tokio::test]
async fn t40_events_after_a_crash() {
    for (row, event, note) in [("h", false, false), ("i", false, true), ("i2", true, false)] {
        let (l, t1) = two(&format!("i40{row}")).await;
        brings(
            &l,
            &choices(&l, |p| if p == APP { "mine" } else { "svapna" }),
            &[&t1],
        )
        .await;
        let kept = word(&base(&l));
        gout(&l.chat().clone, &["update-ref", "refs/svapna/kept", &kept]);
        let (snap, tasks, said) = (l.snap(), l.tasks(), notes(&l));
        let l = l
            .cut(|home, chat| {
                renumbered(home, chat, |r| {
                    (event || r["type"] != "taskBroughtBack") && (note || !is_note(r))
                });
            })
            .await;
        for start in 0..2 {
            assert_eq!(l.recs("taskBroughtBack").len(), 1, "{row} {start}");
            assert_eq!(notes(&l), said, "{row} {start}");
        }
        assert_eq!((l.snap(), l.tasks()), (snap, tasks), "{row}");
        assert_eq!(kept_ref(&l), None, "{row}");
        let messages = l.messages();
        let l = l.restart().await;
        assert_eq!(l.messages(), messages, "{row}: a second start adds nothing");
        l.audit().await;
    }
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
