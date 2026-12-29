//! The press: T-i304-07, 13, 16, 17, 18, 27, the [D] row of 38, and 44.

use std::path::Path;

use serde_json::{Value, json};

use crate::x::*;

const LOCK: &str = "package-lock.json";

/// Makes a stored hold read as one from before the lists, under `reason`.
fn old_hold(home: &Path, chat: &str, reason: &str) {
    for name in ["tasks.jsonl", "messages.jsonl"] {
        let path = home.join("chats").join(chat).join(name);
        let text: String = jsonl(&path)
            .into_iter()
            .map(|mut r| {
                if matches!(
                    r["type"].as_str(),
                    Some("bringBackHeld" | "taskBringBackHeld")
                ) {
                    let fields = r.as_object_mut().expect("record");
                    for new in ["clashes", "total", "others"] {
                        fields.remove(new).expect("a new field");
                    }
                    fields.insert("reason".to_owned(), json!(reason));
                }
                format!("{r}\n")
            })
            .collect();
        std::fs::write(&path, text).expect("records");
    }
}

/// T-i304-07: holds stored before this change are replayed as they are, and the next press stores the list once.
#[tokio::test]
async fn t07_old_holds() {
    let l = L::new("i07").await.and_chat().await;
    l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
    l.at(1);
    let user = |l: &L| l.user("notes.txt", "by the user\n");
    l.done_over(&[a("notes.txt")], user).await;
    l.at(0);
    let first = l.id().to_owned();
    let l = l
        .cut(|home, _| {
            for e in std::fs::read_dir(home.join("chats"))
                .expect("chats")
                .flatten()
            {
                let chat = e.file_name().to_string_lossy().into_owned();
                let old = if chat == first {
                    "changedSince"
                } else {
                    "addedExists"
                };
                old_hold(home, &chat, old);
            }
        })
        .await;
    let mut before = Vec::new();
    for (n, old) in [(0, "changedSince"), (1, "addedExists")] {
        l.at(n);
        let event = l.recs("taskBringBackHeld").pop().expect("held");
        assert_eq!(event["reason"], old);
        assert!(event.get("clashes").is_none(), "{event}");
        before.push((l.tasks(), l.messages()));
    }
    let l = l.restart().await;
    l.audit().await;
    for (n, (tasks, messages)) in before.into_iter().enumerate() {
        l.at(n);
        assert_eq!((l.tasks(), l.messages()), (tasks.clone(), messages));
        assert_eq!(l.click().await["reason"], "clash");
        assert_eq!(l.tasks().len(), tasks.len() + 1);
        assert_eq!(choices(&l, |_| "mine").as_array().expect("list").len(), 1);
        assert_eq!(l.click().await["reason"], "clash");
        assert_eq!(l.tasks().len(), tasks.len() + 1, "stored once");
    }
    l.audit().await;
}

/// T-i304-13: a lock file both sides wrote is settled with one press, and the next task's edit of it goes in by itself.
#[tokio::test]
async fn t13_the_lock_file() {
    for (row, keep, crlf) in [
        ("km", "mine", false),
        ("ks", "svapna", false),
        ("cm", "mine", true),
        ("cs", "svapna", true),
    ] {
        let eol = |text: &str| {
            if crlf {
                text.replace('\n', "\r\n")
            } else {
                text.to_owned()
            }
        };
        let l = L::world(
            &format!("i13{row}"),
            |repo| {
                if crlf {
                    gout(repo, &["config", "core.autocrlf", "true"]);
                }
            },
            |_| {},
        )
        .await;
        let user = eol("{\n  \"by\": \"user\",\n  \"n\": 1\n}\n");
        let work = [wr(LOCK, "{\n  \"by\": \"svapna\",\n  \"n\": 1\n}\n")];
        let t1 = through_over(&l, &work, |l| l.user(LOCK, &user)).await;
        let held = l.recs("taskBringBackHeld").pop().expect("held");
        assert_eq!(held["reason"], "clash", "{row}: {held}");
        assert_eq!(held["clashes"][0]["kind"], "exists", "{row}: {held}");
        brings(&l, &choices(&l, |_| keep), &[&t1]).await;
        let events = l.recs("taskBroughtBack");
        assert_eq!(events.len(), 1, "{row}");
        let by = if keep == "mine" {
            assert_eq!(l.text(LOCK), Some(user.clone()), "{row}");
            assert_eq!(events[0]["kept"], json!([LOCK]), "{row}");
            "user"
        } else {
            let svapnas = eol("{\n  \"by\": \"svapna\",\n  \"n\": 1\n}\n");
            assert_eq!(l.text(LOCK), Some(svapnas), "{row}");
            assert!(backed_up(&l, LOCK, &user), "{row}");
            assert_eq!(events[0]["replaced"], json!([LOCK]), "{row}");
            "svapna"
        };
        let t2 = through(&l, &[ed(LOCK, "\"n\": 1", "\"n\": 2")]).await;
        assert_eq!(l.brought(), [vec![t1], vec![t2]], "{row}");
        let want = eol(&format!("{{\n  \"by\": \"{by}\",\n  \"n\": 2\n}}\n"));
        assert_eq!(l.text(LOCK), Some(want), "{row}");
        assert_eq!(
            l.recs("taskBringBackHeld").len(),
            1,
            "{row}: no second clash"
        );
        l.audit().await;
    }
}

/// T-i304-16 a, b, c: a choice that names no path of the change, or one twice, refuses the press and leaves everything alone.
#[tokio::test]
async fn t16_bad_choices() {
    let (l, t1) = one("i16").await;
    let good = mine(&l)[0].clone();
    let at = |path: &str| {
        let mut c = good.clone();
        c["path"] = json!(path);
        c
    };
    let mut other = good.clone();
    other["keep"] = json!("svapna");
    let outside = l.g.w.base.join("outside.txt");
    std::fs::write(&outside, "outside\n").expect("outside");
    let before = state(&l);
    for list in [
        json!([good, at("src/none.rs")]),
        json!([good, at(UTIL)]),
        json!([good, at("..\\outside.txt")]),
        json!([good, at("../outside.txt")]),
        json!([good, at(&outside.to_string_lossy())]),
        json!([at("src\\app.rs")]),
        json!([at("SRC/APP.RS")]),
        json!([at("")]),
        json!([good, good]),
        json!([good, other]),
    ] {
        let r = press(&l, &list).await;
        assert_eq!(
            (code(&r), reason(&r)),
            (Some(-32602), Some("badChoice")),
            "{list}: {r}"
        );
        assert_eq!(state(&l), before, "{list}");
    }
    let mut odd = good.clone();
    odd["keep"] = json!("both");
    let mut no_path = good.clone();
    no_path.as_object_mut().expect("choice").remove("path");
    for list in [json!([odd]), json!([no_path]), json!("mine")] {
        let r = press(&l, &list).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{list}: {r}");
        assert_eq!(state(&l), before, "{list}");
    }
    brings(&l, &json!([good]), &[&t1]).await;
    let r = press(&l, &json!([good, good])).await;
    assert_eq!(reason(&r), Some("noTaskToBringBack"), "{r}");
    l.audit().await;
}

/// T-i304-16 e: a run going and a read-only chat answer before any choice is looked at.
#[tokio::test]
async fn t16_busy_and_read_only() {
    let (l, _) = one("i16e").await;
    let good = mine(&l)[0].clone();
    let twice = json!([good, good]);
    let mut c = l.listen().await;
    let g = gate();
    let sent = l.g.d.tt.model_requests().len();
    l.g.d
        .tt
        .push(say("held").with_step(0, Step::Gate(g.clone())));
    let r = l.g.d.send(&mut c, l.id(), "go").await;
    assert!(r.get("result").is_some(), "{r}");
    eventually("the held call", || l.g.d.tt.model_requests().len() > sent).await;
    let r = c
        .call(
            "task.bringBack",
            json!({ "chatId": l.id(), "choices": twice }),
        )
        .await;
    assert_eq!(reason(&r), Some("chatBusy"), "{r}");
    g.add_permits(1);
    let _ = l.g.d.collect(&mut c, l.id()).await;
    let (ro, _) = crate::h24::new_chat(&mut c, &l.g.w.plain).await;
    let r = c
        .call("task.bringBack", json!({ "chatId": ro, "choices": twice }))
        .await;
    assert_eq!(reason(&r), Some("readOnly"), "{r}");
}

/// T-i304-17, b, d: a path that became risky asks for its card first; the choices sent with that press are kept nowhere.
#[tokio::test]
async fn t17_card_first() {
    for gone in [false, true] {
        let (l, t1) = one(if gone { "i17b" } else { "i17" }).await;
        let list = svapnas(&l);
        l.config(|c| c.critical_paths.push(APP.to_owned())).await;
        let before = state(&l);
        let twice = json!([list[0], list[0]]);
        assert_eq!(reason(&press(&l, &twice).await), Some("badChoice"));
        assert_eq!(state(&l), before, "d: no card stored");
        let r = press(&l, &list).await;
        let card = l.card();
        assert_eq!(
            r["result"],
            json!({ "taskIds": [t1], "broughtBack": false, "reviewCardId": card["cardId"] }),
            "{r}"
        );
        assert_eq!(l.snap(), before.0);
        assert_eq!(backups(&l).len(), before.4);
        let records = format!("{:?}{:?}", l.tasks(), l.messages());
        assert!(!records.contains("\"keep\""), "{records}");
        if gone {
            l.user(APP, "v1\n");
            assert_eq!(
                l.bring().await,
                json!({ "taskIds": [t1], "broughtBack": true })
            );
        } else {
            let r = l.bring().await;
            assert_eq!(r["reason"], "clash", "{r}");
            assert_eq!(
                l.trail(),
                ["held clash", "answered broughtBack", "held clash"]
            );
            assert_eq!(l.text(APP).as_deref(), Some("mine\n"));
            brings(&l, &svapnas(&l), &[&t1]).await;
            assert!(backed_up(&l, APP, "mine\n"));
        }
        assert_eq!(l.cards().len(), 1, "no second card");
        assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
        l.audit().await;
    }
}

/// T-i304-17 c: a crash after the answer is stored: the start holds the change on the clash and chooses nothing.
#[tokio::test]
async fn t17_c_crash_after_the_answer() {
    let (l, t1) = one("i17c").await;
    l.config(|c| c.critical_paths.push(APP.to_owned())).await;
    press(&l, &svapnas(&l)).await;
    l.bring().await;
    let before = l.snap();
    let l = l
        .cut(|home, chat| {
            let dir = home.join("chats").join(chat);
            let tasks = jsonl(&dir.join("tasks.jsonl"));
            let answer = tasks.iter().position(|r| r["type"] == "reviewAnswered");
            let kept = &tasks[..=answer.expect("the answer")];
            let text: String = kept.iter().map(|r| format!("{r}\n")).collect();
            std::fs::write(dir.join("tasks.jsonl"), text).expect("tasks");
            let messages = jsonl(&dir.join("messages.jsonl"));
            let card = messages.iter().find(|r| r["type"] == "reviewCard");
            let end = card.expect("the card")["seq"].as_u64();
            keep_messages(home, chat, |r| r["seq"].as_u64() <= end);
        })
        .await;
    assert_eq!(
        l.trail(),
        ["held clash", "answered broughtBack", "held clash"]
    );
    assert_eq!(l.snap(), before);
    brings(&l, &mine(&l), &[&t1]).await;
    assert_eq!(l.text(APP).as_deref(), Some("mine\n"));
    l.audit().await;
}

/// T-i304-17 e: another path that became risky after the answer needs its own card before any choice counts.
#[tokio::test]
async fn t17_e_newly_risky_after_the_answer() {
    let (l, t1) = two("i17e").await;
    l.config(|c| c.critical_paths.push(APP.to_owned())).await;
    press(&l, &svapnas(&l)).await;
    l.bring().await;
    l.hooks("src");
    let before = l.snap();
    let r = press(&l, &svapnas(&l)).await;
    assert_eq!(l.cards().len(), 2, "{r}");
    assert_eq!(r["result"]["reviewCardId"], l.card()["cardId"], "{r}");
    assert_eq!(r["result"]["taskIds"], json!([t1]));
    assert_eq!(l.snap(), before);
    l.audit().await;
}

/// T-i304-18: closes, starts and stale presses never choose; a press with a new list brings everything in one change.
#[tokio::test]
async fn t18_only_the_press_chooses() {
    let (l, t1) = two("i18").await;
    let before = l.snap();
    let t2 = l.done(&[m(README)]).await;
    let t3 = l.marked(&[a("notes.txt")]).await;
    let l = l.restart().await.restart().await;
    assert_eq!(l.snap(), before);
    let stale = svapnas(&l);
    l.user(APP, "mine again\n");
    let before = l.snap();
    assert_eq!(press(&l, &stale).await["result"]["reason"], "clash");
    let t4 = l.done(&[a("more.txt")]).await;
    assert_eq!(l.snap(), before);
    assert_eq!(backups(&l), Vec::new());
    let held = l.recs("taskBringBackHeld");
    assert_eq!(
        held.last().expect("held")["reason"],
        "earlierNotBroughtBack"
    );
    for r in l.g.d.tt.model_requests() {
        let tools = r.body["tools"].to_string();
        for word in ["choices", "bringBack", "bring_back"] {
            assert!(!tools.contains(word), "{word}: {tools}");
        }
    }
    let list = choices(&l, |p| if p == APP { "mine" } else { "svapna" });
    brings(&l, &list, &[&t1, &t2, &t3, &t4]).await;
    assert_eq!(l.trecs("broughtBack").len(), 1);
    assert_eq!(l.text(APP).as_deref(), Some("mine again\n"));
    assert_eq!(l.text(UTIL).as_deref(), Some("v2\n"));
    assert_eq!(l.text("more.txt").as_deref(), Some("new\n"));
    l.audit().await;
}

/// T-i304-27 a, b, c, f: with a task open, "Keep mine" is refused, with a bad path that comes first, and "Use svapna's" alone works.
#[tokio::test]
async fn t27_keep_mine_with_a_task_open() {
    let (l, t1) = two("i27").await;
    l.config(|c| c.critical_paths.push(APP.to_owned())).await;
    l.leave(&[ed(APP, "v2", "v3")]).await;
    let before = state(&l);
    let some = choices(&l, |p| if p == APP { "mine" } else { "svapna" });
    for list in [mine(&l), some.clone()] {
        let r = press(&l, &list).await;
        assert_eq!(
            (code(&r), reason(&r)),
            (Some(-32602), Some("keepNeedsAll")),
            "{r}"
        );
        assert_eq!(state(&l), before, "no card either");
    }
    let mut bad = some[0].clone();
    bad["path"] = json!("src/none.rs");
    let r = press(&l, &json!([some[0], some[1], bad])).await;
    assert_eq!(reason(&r), Some("badChoice"), "{r}");
    assert_eq!(state(&l), before);
    l.config(|c| c.critical_paths.retain(|p| p != APP)).await;
    brings(&l, &svapnas(&l), &[&t1]).await;
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    assert_eq!(
        in_copy(&l, APP).as_deref(),
        Some("v3\n"),
        "the open edit stays"
    );
    l.audit().await;
}

/// T-i304-27 d, e: once the open task is discarded or closed, "Keep mine" works on the last task's commit, and later tasks never replace the file.
#[tokio::test]
async fn t27_keep_mine_after_the_open_task() {
    for discard in [true, false] {
        let (l, t1) = one(if discard { "i27d" } else { "i27e" }).await;
        let t2 = l.leave(&[ed(APP, "v2", "v3")]).await;
        let mut tasks = vec![&t1];
        if discard {
            l.act_ok("discard").await;
        } else {
            let ev = l.run(vec![calls(&[finish("more")])]).await;
            assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
            l.settled(&t2).await;
            assert_eq!(l.click().await["reason"], "clash");
            tasks.push(&t2);
        }
        let on = l.trecs("finished").pop().expect("finished")["commit"].clone();
        brings(&l, &mine(&l), &tasks).await;
        let kept = word(&base(&l));
        assert_eq!(parents(&l.chat().clone, &kept), [word(&on)]);
        assert_eq!(copy_head(&l), kept);
        assert_eq!(in_copy(&l, APP).as_deref(), Some("mine\n"));
        l.user(APP, "mine, later\n");
        let t3 = l.done(&[m(README)]).await;
        assert_eq!(l.brought().pop(), Some(vec![t3]));
        assert_eq!(l.text(APP).as_deref(), Some("mine, later\n"));
        l.audit().await;
    }
}

/// T-i304-38 over the pipe: when the backups can't be made the press answers an error, stores and sends nothing, and works once they can.
#[tokio::test]
async fn t38_no_backups() {
    let (l, t1) = two("i38").await;
    let list = choices(&l, |p| if p == APP { "mine" } else { "svapna" });
    let before = state(&l);
    let mut c = l.listen().await;
    let broken = NoBackups::new(&l);
    let r = press(&l, &list).await;
    drop(broken);
    assert_eq!(code(&r), Some(-32603), "{r}");
    assert_eq!(state(&l), before);
    assert!(c.quiet(l.id(), std::time::Duration::from_millis(500)).await);
    brings(&l, &list, &[&t1]).await;
    l.audit().await;
}

async fn press_as(l: &L, chat: &str, list: &Value) -> Value {
    let mut c = l.g.d.client().await;
    c.call("task.bringBack", json!({ "chatId": chat, "choices": list }))
        .await
}

/// T-i304-44 a: two windows press at once: one brings back, once.
#[tokio::test]
async fn t44_two_windows() {
    let (l, _) = two("i44a").await;
    let list = choices(&l, |p| if p == APP { "mine" } else { "svapna" });
    let (one, two) = tokio::join!(press_as(&l, l.id(), &list), press_as(&l, l.id(), &list));
    let worked = [&one, &two]
        .iter()
        .filter(|r| r["result"]["broughtBack"] == true)
        .count();
    assert_eq!(worked, 1, "{one} {two}");
    for r in [&one, &two] {
        assert!(
            r["result"]["broughtBack"] == true
                || matches!(reason(r), Some("chatBusy" | "noTaskToBringBack")),
            "{r}"
        );
    }
    assert_eq!(l.trecs("broughtBack").len(), 1);
    assert_eq!(notes(&l).len(), 1);
    assert!(backed_up(&l, UTIL, "util by the user\n"));
    l.audit().await;
}

/// T-i304-44 b, c: two chats on one folder press "Use svapna's" on the same file: with other versions the later one asks again, with the same version it has nothing left to write.
#[tokio::test]
async fn t44_two_chats() {
    for same in [false, true] {
        let name = if same { "i44c" } else { "i44b" };
        let l = L::new(name).await.and_chat().await;
        l.at(1);
        l.leave(&[ed(APP, "v1", if same { "v2" } else { "w2" })])
            .await;
        l.at(0);
        l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
        let (first, list0) = (l.id().to_owned(), svapnas(&l));
        l.at(1);
        l.closing(vec![calls(&[finish("did it")])]).await;
        let (second, list1) = (l.id().to_owned(), svapnas(&l));
        let (r0, r1) = tokio::join!(press_as(&l, &first, &list0), press_as(&l, &second, &list1));
        let worked = |r: &Value| r["result"]["broughtBack"] == true;
        assert!(backed_up(&l, APP, "mine\n"), "{name}");
        if same {
            assert!(worked(&r0) && worked(&r1), "{r0} {r1}");
            assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
        } else {
            assert_ne!(worked(&r0), worked(&r1), "{r0} {r1}");
            let (late, won) = if worked(&r0) {
                (&r1, "v2\n")
            } else {
                (&r0, "w2\n")
            };
            assert_eq!(late["result"]["reason"], "clash", "{late}");
            assert_eq!(l.text(APP).as_deref(), Some(won));
        }
        l.audit().await;
    }
}

/// T-i304-44 d: a press while another chat's task closes on the same file: the file is one version, whole, and the user's is safe.
#[tokio::test]
async fn t44_press_while_another_closes() {
    let l = L::new("i44d").await.and_chat().await;
    l.at(1);
    l.leave(&[ed(APP, "v1", "w2"), m(UTIL)]).await;
    l.at(0);
    let t1 = l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
    let (first, list) = (l.id().to_owned(), svapnas(&l));
    l.at(1);
    let close = l.closing(vec![calls(&[finish("did it")])]);
    let (r, t2) = tokio::join!(press_as(&l, &first, &list), close);
    assert_eq!(
        r["result"],
        json!({ "taskIds": [t1], "broughtBack": true }),
        "{r}"
    );
    assert_eq!(l.text(APP).as_deref(), Some("v2\n"));
    assert!(backed_up(&l, APP, "mine\n"));
    assert_eq!(l.trail(), ["held clash"], "{t2} never replaces it");
    assert_eq!(l.text(UTIL).as_deref(), Some("v1\n"));
    l.audit().await;
}
