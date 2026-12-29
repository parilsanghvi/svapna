//! What a start does for the list, on the real chats (T-D9-11 d and e, 21, 35 to 38 and 47; N7, N19).

use std::os::windows::fs::OpenOptionsExt as _;

use serde_json::{Value, json};

use crate::h::put;
use crate::nodes::{PA, PB};
use crate::support::{jsonl, reason};
use crate::x::*;

const COMMITS: &str = "Short commits.";
const RUN: &str = "019b4b3c-6d00-7a31-8f0e-2d4c6b8a9e01";

fn both() -> Vec<String> {
    want(&[(W1, PNPM), (W2, COMMITS)])
}

/// `w0000001` from CH1, `w0000002` from the box and `w0000003` from CH2, in chats that hold a message too.
async fn three(label: &str) -> X {
    let mut x = X::new(label).await;
    let (ch1, ch2) = (x.at.ch1.clone(), x.at.ch2.clone());
    let mut c = x.client().await;
    x.w.run(&mut c, &ch1).await;
    x.w.run(&mut c, &ch2).await;
    x.add(&ch1, PNPM).await;
    x.save(json!([typed(COMMITS)])).await;
    x.add(&ch2, "Third rule").await;
    x
}

fn all() -> Vec<String> {
    want(&[(W1, PNPM), (W2, COMMITS), (W3, "Third rule")])
}

fn left(id: &str) -> String {
    format!("left {id} sourceGone svapna")
}

/// SL8: what the validator called an action habit is on the user's list and not on the agent's, also after a start.
#[tokio::test(flavor = "multi_thread")]
async fn sl8_what_waits_for_a_yes() {
    let off = three("sl8").await.stop().await;
    off.edit_pending(|file| file["items"][W1]["acts"] = json!(true));
    let mut x = off.start().await;
    for _ in 0..2 {
        let items = x.listed(PA).await;
        let why = items.iter().map(|item| (&item["id"], &item["hiddenWhy"]));
        let hidden: Vec<_> = why.filter(|(_, why)| !why.is_null()).collect();
        assert_eq!(hidden, [(&json!(W1), &json!("needsYou"))]);
        assert_eq!(items.len(), 3, "the user sees it");
        assert!(items.iter().all(|item| item["shown"] == (item["id"] != W1)));
        x = x.restart().await;
    }
    x.w.stop().await;
}

/// The rows a to c, i, m and n of T-D9-35 in one start.
#[tokio::test(flavor = "multi_thread")]
async fn t35_forged_items() {
    let x = three("t35").await;
    let (at, off) = (x.at.clone(), x.stop().await);
    let files = off.files();
    let x = off.start().await;
    assert_eq!(x.files(), files, "a");

    let off = x.stop().await;
    let records = jsonl(&off.chat_file(&at.ch1, "messages.jsonl"));
    let message = seq_of(&records, "userMessage");
    let other = seq_of(&records, "taskState");
    let source = |chat: &str, seq: u64| json!({ "chat": chat, "seq": seq, "span": 0 });
    let form = json!({ "form": "preferences" });
    let nobody = "9d5b0c1e-1f2a-4b3c-8d4e-5f6a7b8c9d0e";
    off.edit_pending(|file| {
        for (id, text, source) in [
            ("w0000091", PUSH, source(&at.ch1, other)),
            ("w0000092", "hi", source(&at.ch1, message)),
            ("w0000093", PUSH, form),
            ("w0000094", "From no chat", source(nobody, 3)),
        ] {
            file["items"][id] = forged(id, text, &source);
        }
    });
    let mut item = forged("w0000095", PNPM, &source(&at.ch1, 1));
    item["project"] = json!(PB);
    let file = json!({ "v": 1, "items": { "w0000095": item } });
    put(&off.pending_file(PB), file.to_string());
    let seam = off.seam.clone();
    seam.steps.hold("append ledger.jsonl");
    let mut x = off.starting().await;
    seam.steps.held("append ledger.jsonl").await;
    assert_eq!(told(&x.a), [""; 0], "nothing is written yet");
    seam.steps.release();
    x.settle().await;
    let mut kept = all();
    kept.push("w0000094 From no chat".to_owned());
    assert_eq!(x.items().await, kept, "b, c, i gone and m kept");
    assert_eq!(x.listed(PB).await, Vec::<Value>::new(), "n");
    let mut gone = x.ledger().split_off(3);
    gone.sort();
    let ids = ["w0000091", "w0000092", "w0000093", "w0000095"];
    assert_eq!(gone, ids.map(left));
    let mut projects = told(&x.a);
    projects.sort();
    assert_eq!(projects, [PA, PB], "each project once");
    x.w.stop().await;
}

/// The rows d, e, g, h, k and l of T-D9-35, and the rows a, b and g of T-D9-47.
#[tokio::test(flavor = "multi_thread")]
async fn t35_t47_changed_sources() {
    let mut x = three("t35-changed").await;
    let ch1 = x.at.ch1.clone();
    let drops = json!({ "itemId": W3 });
    x.a.call("pending.drop", drops).await;
    let off = x.stop().await;
    let third = jsonl(&off.chat_file(&off.at.ch2, "messages.jsonl"));
    let seq = seq_of(&third, "remembered");
    let source = json!({ "chat": off.at.ch2, "seq": seq, "span": 0 });
    off.edit_pending(|file| {
        file["items"][W1]["text"] = json!(PUSH);
        file["items"][W2]["text"] = json!("a\u{202e}\nb");
        file["items"][W3] = forged(W3, "Third rule", &source);
        file["items"]["w0000091"] = forged("w0000091", "Third rule", &source);
    });
    let mut x = off.start().await;
    assert_eq!(x.items().await, both(), "35 d and e, 47 a to c");
    let ledger = x.ledger();
    assert_eq!(
        ledger[3..],
        [format!("left {W3} dropped user"), left("w0000091")]
    );
    x.check("35 d, e");
    let files = x.files();
    let x = x.restart().await;
    assert_eq!(x.files(), files, "a second start");

    let off = x.stop().await;
    off.edit_records(&ch1, |record| {
        record["spans"][0]["origin"] = json!("pasted");
    });
    let mut x = off.start().await;
    assert_eq!(x.items().await, want(&[(W2, COMMITS)]), "h");
    assert_eq!(x.ledger().last(), Some(&left(W1)));
    let (id, _) = x.add(&ch1, PNPM).await;
    let off = x.stop().await;
    let file = off.chat_file(&ch1, "messages.jsonl");
    let records = jsonl(&file);
    let mut text = String::new();
    for mut record in records {
        if record["itemId"] == json!(id) {
            record = json!({ "v": record["v"], "seq": record["seq"],
                "storedAt": record["storedAt"], "type": "harnessNote", "text": "x" });
        }
        text.push_str(&record.to_string());
        text.push('\n');
    }
    put(&file, text);
    off.edit_box(|file| file["spans"][0]["origin"] = json!("pasted"));
    let mut x = off.start().await;
    assert_eq!(x.items().await, want(&[]), "g, k");
    let mut gone = x.ledger().split_off(7);
    gone.sort();
    assert_eq!(gone, [left(W2), left(&id)]);

    let (id, _) = x.add(&ch1, PNPM).await;
    let r = x.a.on("chat.delete", &ch1).await;
    assert!(r.get("result").is_some(), "{r}");
    let off = x.stop().await;
    let mut x = off.start().await;
    assert_eq!(x.items().await, want(&[(&id, PNPM)]), "l");
    let off = x.stop().await;
    off.edit_pending(|file| file["items"][&id]["text"] = json!(PUSH));
    let mut x = off.start().await;
    assert_eq!(x.items().await, want(&[(&id, PUSH)]), "47 g");
    x.w.stop().await;
}

/// The rows a to c, f and k of T-D9-36, and f of T-D9-47.
#[tokio::test(flavor = "multi_thread")]
async fn t36_a_chat_that_cannot_be_read() {
    for row in ["locked", "damaged", "newer"] {
        let x = three("t36").await;
        let ch1 = x.at.ch1.clone();
        let off = x.stop().await;
        let file = off.chat_file(&ch1, "messages.jsonl");
        let good = std::fs::read_to_string(&file).expect("messages");
        off.edit_pending(|file| file["items"][W1]["text"] = json!(PUSH));
        let mut lock = None;
        match row {
            "locked" => {
                let mut open = std::fs::OpenOptions::new();
                let open = open.read(true).share_mode(0).open(&file);
                lock = Some(open.expect("lock it"));
            }
            "damaged" => put(&file, good.replacen('{', "", 1)),
            _ => put(&file, good.replacen("\"v\":1", "\"v\":99", 1)),
        }
        let mut x = off.start().await;
        let mut now = all();
        now[0] = format!("{W1} {PUSH}");
        assert_eq!(x.items().await, now, "{row}: kept as it is");
        assert_eq!(x.ledger().len(), 3, "{row}");
        drop(lock);
        let off = x.stop().await;
        put(&file, good);
        let mut x = off.start().await;
        assert_eq!(x.items().await, all(), "{row}: the next start");
        let off = x.stop().await;
        off.edit_records(&ch1, |record| record["itemId"] = json!("w0000077"));
        std::fs::remove_file(off.box_file()).expect("36 f");
        let mut x = off.start().await;
        let ids: Vec<_> = x.items().await;
        let ours: Vec<_> = ids
            .iter()
            .filter(|item| !item.contains("w0000077"))
            .collect();
        assert_eq!(ours, [&format!("{W3} Third rule")], "{row}: gone now");
        x.w.stop().await;
    }
}

/// T-D9-36: neither the item nor its chat can be read, so it stays until one can.
#[tokio::test(flavor = "multi_thread")]
async fn t36_a_damaged_item_of_a_locked_chat() {
    let x = three("t36-both").await;
    let ch1 = x.at.ch1.clone();
    let off = x.stop().await;
    off.edit_pending(|file| file["items"][W1]["source"] = json!("lost"));
    let mut open = std::fs::OpenOptions::new();
    let open = open.read(true).share_mode(0);
    let lock = open.open(off.chat_file(&ch1, "messages.jsonl"));
    let x = off.start().await;
    assert_eq!(x.ledger().len(), 3, "nothing left: {:?}", x.ledger());
    let off = x.stop().await;
    drop(lock.expect("lock it"));
    let mut x = off.start().await;
    assert_eq!(x.items().await, all(), "the next start");
    x.check("36");
    x.w.stop().await;
}

/// The rows a to c of T-D9-37, T-D9-21 a, and N19.
#[tokio::test(flavor = "multi_thread")]
async fn t37_records_without_items() {
    let mut x = three("t37").await;
    let (ch1, ch2) = (x.at.ch1.clone(), x.at.ch2.clone());
    let at = x.listed(PA).await[0]["at"].clone();
    let calls = x.w.tt.requests().len();
    let before = (x.w.d().messages(&ch1), x.w.d().tasks(&ch1));
    let off = x.stop().await;
    std::fs::remove_file(off.pending_file(PA)).expect("the file");
    let mut x = off.start().await;
    assert_eq!(x.items().await, all(), "b");
    let items = x.listed(PA).await;
    let first = items.iter().find(|item| item["id"] == W1);
    assert_eq!(first.expect("the item")["at"], at, "b: the record's time");
    assert_eq!(x.ledger().len(), 3, "b");
    assert_eq!((x.w.d().messages(&ch1), x.w.d().tasks(&ch1)), before);
    assert_eq!(x.w.tt.requests().len(), calls);

    x.a.call("pending.drop", json!({ "itemId": W1 })).await;
    for _ in 0..2 {
        x = x.restart().await;
        assert_eq!(x.items().await, all()[1..], "c, 21 a");
    }
    let off = x.stop().await;
    std::fs::remove_file(off.pending_file(PA)).expect("the file");
    let deleted = off.chat_file(&ch2, "deleted.json");
    let how = json!({ "v": 1, "deletedAt": "2026-12-23T00:00:00Z" });
    put(&deleted, how.to_string());
    let mut x = off.start().await;
    assert_eq!(x.items().await, want(&[(W2, COMMITS)]), "N19");
    let off = x.stop().await;
    std::fs::remove_dir_all(off.home().join("dreams")).expect("dreams");
    let mut x = off.start().await;
    let items = x.items().await;
    assert!(items.contains(&format!("{W1} {PNPM}")), "a: {items:?}");
    assert_eq!(items.len(), 2, "a: {items:?}");
    x.check("a");
    x.w.stop().await;
}

/// T-D9-38 1, 2 and 4: a task waits for the check, and only a start reads the files.
#[tokio::test(flavor = "multi_thread")]
async fn t38_before_any_task() {
    let x = three("t38").await;
    let ch1 = x.at.ch1.clone();
    let off = x.stop().await;
    off.edit_pending(|file| {
        let source = json!({ "chat": ch1, "seq": 1, "span": 0 });
        file["items"][W5] = forged(W5, PUSH, &source);
    });
    off.seam.steps.hold("list pending");
    let seam = off.seam.clone();
    let mut x = off.starting().await;
    seam.steps.held("list pending").await;
    let calls = x.w.tt.model_requests().len();
    x.w.tt.push(crate::support::cut_off("ok"));
    let mut window = x.w.c().await;
    let ch3 = x.at.ch3.clone();
    let sent = window.say(&ch3, "go").await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(x.w.tt.model_requests().len(), calls, "1: the task waits");
    assert_eq!(window.has(sent), None);
    seam.steps.release();
    let r = window.answer(sent).await;
    assert!(r.get("result").is_some(), "{r}");
    crate::w::until("the task", || x.w.tt.model_requests().len() > calls).await;
    x.w.quiet().await;
    x.settle().await;
    assert_eq!(x.items().await, all());
    assert_eq!(x.ledger().last(), Some(&left(W5)));

    let home = x.home();
    let file = home
        .join("dreams")
        .join("pending")
        .join(format!("{PA}.json"));
    let mut on_disk: Value =
        serde_json::from_slice(&std::fs::read(&file).expect("it")).expect("json");
    let source = json!({ "chat": ch1, "seq": 1, "span": 0 });
    on_disk["items"][W5] = forged(W5, PUSH, &source);
    on_disk["items"][W1]["text"] = json!(PUSH);
    put(&file, on_disk.to_string());
    let prefs = home.join("projects").join(format!("{PA}.preferences.json"));
    std::fs::remove_file(&prefs).expect("the box");
    assert_eq!(x.items().await, all(), "4: its own list");
    let ch2 = x.at.ch2.clone();
    let (id, _) = x.add(&ch2, "Fourth rule").await;
    let written = std::fs::read_to_string(&file).expect("the file");
    assert!(!written.contains(PUSH), "4: written over");
    let mut now = all();
    now.push(format!("{id} Fourth rule"));
    now.sort();
    assert_eq!(x.items().await, now);
    let mut x = x.restart().await;
    now.retain(|item| !item.starts_with(W2));
    assert_eq!(x.items().await, now, "4: the next start");
    x.w.stop().await;
}

/// T-D9-11 d and T-D9-38 3: a dream run in doubt that memory can't settle.
#[tokio::test(flavor = "multi_thread")]
async fn t11_t38_a_run_in_doubt() {
    let mut x = three("t11-d").await;
    let (ch1, commit) = (x.at.ch1.clone(), x.w.head());
    let off = x.stop().await;
    let source = json!({ "chat": ch1, "seq": 1, "span": 0 });
    off.edit_pending(|file| file["items"][W5] = forged(W5, PUSH, &source));
    let run = off.home().join("dreams").join("runs").join(RUN);
    let at = "2026-12-22T22:00:00.000Z";
    put(
        &run.join("meta.json"),
        format!(
            "{{\"v\":1,\"run\":\"{RUN}\",\"trigger\":\"schedule\",\"startedAt\":\"{at}\",\"ended\":null}}"
        ),
    );
    put(
        &run.join("result.json"),
        format!(
            "{{\"v\":1,\"run\":\"{RUN}\",\"base\":\"{commit}\",\"memory\":true,\"at\":\"{at}\",\"changes\":[]}}"
        ),
    );
    let mut off = off;
    off.opts.git = None;
    let before = off.files();
    x = off.start().await;
    assert_eq!(x.items().await, all(), "38 3: hidden meanwhile");
    let params = json!({ "projectId": PA, "spans": [typed("Use bun.")] });
    for (method, params) in [
        ("pending.add", X::rem(&ch1, "Use tabs.")),
        ("pending.drop", json!({ "itemId": W1 })),
        ("project.setPreferences", params),
    ] {
        let r = x.a.call(method, params).await;
        assert_refused(method, &r, &json!({ "reason": "dreamStateBusy" }));
    }
    assert_eq!((x.files(), told(&x.a)), (before, vec![]));
    let mut off = x.stop().await;
    std::fs::remove_dir_all(&run).expect("the run");
    off.opts.git = crate::w::Opts::default().git;
    let mut x = off.start().await;
    assert_eq!(x.items().await, all());
    assert_eq!(
        x.ledger().last(),
        Some(&left(W5)),
        "removed once it is settled"
    );
    x.add(&ch1, "Use tabs.").await;
    x.check("t38 3");
    x.w.stop().await;
}

/// T-D9-11 e.
#[tokio::test(flavor = "multi_thread")]
async fn t11_dream_state_that_cannot_be_read() {
    for row in ["ledger", "newer candidates", "a linked folder"] {
        let x = three("t11-e").await;
        let ch1 = x.at.ch1.clone();
        let off = x.stop().await;
        let dreams = off.home().join("dreams");
        let (ledger, pending) = (dreams.join("ledger.jsonl"), dreams.join("pending"));
        let good = std::fs::read(&ledger).expect("the ledger");
        let newer = dreams.join("candidates").join("user.json");
        let aside = off.home().join("aside");
        match row {
            "ledger" => {
                put(&ledger, [b"not json\n", good.as_slice()].concat());
                let _ = std::fs::remove_file(dreams.join("ledger.snapshot.json"));
            }
            "newer candidates" => put(&newer, "{\"v\":99}"),
            _ => {
                std::fs::rename(&pending, &aside).expect("aside");
                crate::h::junction(&pending, &aside);
            }
        }
        let mut x = off.starting().await;
        let before = x.files();
        let spans = json!({ "projectId": PA, "spans": [typed("Use bun.")] });
        for (method, params) in [
            ("pending.add", X::rem(&ch1, "Use tabs.")),
            ("pending.drop", json!({ "itemId": W1 })),
            ("pending.list", json!({ "projectId": PA })),
            ("project.setPreferences", spans),
        ] {
            let r = x.a.call(method, params).await;
            assert_eq!(
                reason(&r),
                Some("dreamStateUnavailable"),
                "{row}, {method}: {r}"
            );
        }
        assert_eq!((x.files(), told(&x.a)), (before, vec![]), "{row}");
        let mut c = x.client().await;
        x.w.run(&mut c, &ch1).await;
        let off = x.stop().await;
        match row {
            "ledger" => put(&ledger, &good),
            "newer candidates" => std::fs::remove_file(&newer).expect("remove"),
            _ => {
                std::fs::remove_dir(&pending).expect("the link");
                std::fs::rename(&aside, &pending).expect("back");
            }
        }
        let mut x = off.start().await;
        assert_eq!(x.items().await, all(), "{row}: repaired");
        x.add(&ch1, "Use tabs.").await;
        x.check(row);
        x.w.stop().await;
    }
}
