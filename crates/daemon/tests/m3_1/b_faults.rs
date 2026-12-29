//! Memory that can't be read when a task opens (PN2, PN5, PN6, UH2, UH5, RC8): T-M3-06 to 08 and 76 (a).

use svapna_agent::memory::StartMemory;
use svapna_memory::{RepoState, UnavailableReason};
use svapna_store::git::{FoundKind, GuardCheck, GuardFound};

use crate::build::Files;
use crate::d_text::hostile;
use crate::fix::*;
use crate::h::{Lab, put, remove_folder};
use crate::nodes::{PA, ROOT_USER, with_line};
use crate::support::{Step, call, gate, say, turn};
use crate::w::*;

/// T-M3-06, 98 (PN2, PN6): each of the nine reasons is recorded by its name alone.
#[tokio::test(flavor = "multi_thread")]
async fn t06_the_nine_names() {
    let path = "projects/NODE-TEXT.md".to_owned();
    let rows = [
        (UnavailableReason::GitMissing, "gitMissing"),
        (UnavailableReason::GitTooOld, "gitTooOld"),
        (
            UnavailableReason::GuardFailed {
                check: GuardCheck::Contents,
                found: Some(GuardFound {
                    path: "C:\\NODE-TEXT\\memory.git\\NODE-TEXT".into(),
                    inside: "NODE-TEXT".into(),
                    what: FoundKind::Extra,
                }),
                is_unread: false,
            },
            "guardFailed",
        ),
        (UnavailableReason::RepoMissing, "repoMissing"),
        (UnavailableReason::NewerFormat { path }, "newerFormat"),
        (UnavailableReason::CorruptObject, "corruptObject"),
        (UnavailableReason::ReaderFailed, "readerFailed"),
        (
            UnavailableReason::StartCheckFailed { problems: vec![] },
            "startCheckFailed",
        ),
        (UnavailableReason::IoFailed, "ioFailed"),
    ];
    for (reason, name) in rows {
        let state = RepoState::Unavailable { reason };
        let u = U::on(unrecorded("nine", &mem()), state);
        let opened = u.open(PA, 2_000).await;
        let start = serde_json::to_value(&opened.start).expect("json");
        assert_eq!(start, unavailable(name), "{name}");
        assert_eq!(opened.section, "", "{name}");
        assert_eq!(u.steps.log(), ["check"], "{name}: nothing read");
    }
}

/// T-M3-06, 07, 33 (PN2, PN5, PN6, M3-A7): a real fault of memory's repo opens the task without memory, and the task runs to its end.
#[tokio::test(flavor = "multi_thread")]
async fn t06_t07_a_real_fault() {
    type Break = fn(&Lab);
    let rows: [(&str, Break, Files); 6] = [
        ("gitMissing", |_| {}, mem_c()),
        (
            "guardFailed",
            |lab| put(&lab.repo().join("commondir"), "..\n"),
            mem_c(),
        ),
        ("repoMissing", |lab| remove_folder(&lab.repo()), mem_c()),
        (
            "newerFormat",
            |lab| {
                let root = with_line(ROOT_USER, "v", "v = 3\n");
                let files = [("user/root.md", root.as_bytes())];
                let newer = lab.commit(&[lab.mem.commit], "newer", &files);
                lab.set_live(newer);
                record(lab, newer);
            },
            mem_c(),
        ),
        (
            "corruptObject",
            |lab| {
                let at = format!("projects/{PA}/nodes/0d4vh8tr.md");
                let good = lab.id_at(lab.mem.commit, &at);
                lab.put_in_place_of(good, lab.object("blob", b"NODE-TEXT other"));
            },
            mem_c(),
        ),
        ("startCheckFailed", |_| {}, hostile()),
    ];
    for (reason, change, tree) in rows {
        let lab = trusted(reason, &tree);
        change(&lab);
        let mut opts = Opts::default();
        if reason == "gitMissing" {
            opts.git = None;
        }
        let w = W::on(lab, &opts).await;
        let mut c = w.client().await;
        let chat = w.chat(&mut c, "pa").await;
        w.tt.push(crate::h24::one(
            "read_file",
            &serde_json::json!({ "path": "a.txt" }),
        ));
        let req = w.task(&mut c, &chat).await;
        assert_eq!(w.sm(&chat), unavailable(reason), "{reason}");
        assert_eq!(sys(&req), prompt(), "{reason}");
        let records = std::fs::read_to_string(w.d().chat_dir(&chat).join("tasks.jsonl"));
        let records = records.expect("tasks");
        for never in [CANARY, "problems", "check\"", "path"] {
            assert!(!records.contains(never), "{reason}: {never} in {records}");
        }
        w.stop().await;
    }
}

type Fault = fn(&Lab, &str);

/// T-M3-08 (PN2, UH5, IF1): a read that fails after the check gives nothing of memory, whatever was read before it.
#[tokio::test(flavor = "multi_thread")]
async fn t08_a_failed_read() {
    let other: Fault = |lab, at| {
        let good = lab.id_at(lab.mem.commit, at);
        lab.put_in_place_of(good, lab.object("blob", b"NODE-TEXT-FAULT"));
    };
    let gone: Fault = |lab, at| {
        let good = lab.id_at(lab.mem.commit, at);
        std::fs::remove_file(lab.loose(good)).expect("remove");
    };
    let reads = [
        ("tree", format!("projects/{PA}/nodes")),
        ("user/root", "user/root.md".to_owned()),
        ("PA/root", format!("projects/{PA}/root.md")),
        ("user/7k2m9qxa", "user/nodes/7k2m9qxa.md".to_owned()),
        ("PA/9c3t6fyz", format!("projects/{PA}/nodes/9c3t6fyz.md")),
    ];
    for (step, at) in &reads {
        for (what, fault) in [("replaced", other), ("gone", gone)] {
            let u = U::of("faulty", &mem());
            fault(&u.lab, at);
            let opened = u.open(PA, 2_000).await;
            let start = serde_json::to_value(&opened.start).expect("json");
            assert_eq!(start, unavailable("corruptObject"), "{step} {what}");
            assert_eq!(opened.section, "", "{step} {what}");
            // An object that isn't there is missed when the commit's files are listed.
            let last = if what == "gone" { "tree" } else { *step };
            assert_eq!(u.steps.log().last(), Some(&last.to_owned()), "{what}");
        }
    }
}

/// T-M3-08 (PN2, PN6): a file that isn't one of svapna's, with memory itself still usable, is `readFailed`.
#[tokio::test(flavor = "multi_thread")]
async fn t08_read_failed() {
    let not_ours = "NODE-TEXT, not a memory\n".to_owned();
    let loose = mem().node("PA/nodes/9c3t6fyz");
    let text = loose.to_bytes(&crate::build::full("PA/nodes/9c3t6fyz"));
    let text = String::from_utf8(text.expect("a node")).expect("text");
    let spaced = text.replacen("v = 1", "v  =  1", 1);
    assert_ne!(spaced, text);
    let large = format!("{text}{}", "x".repeat(70 * 1024));
    for (what, bytes) in [
        ("unreadable", not_ours),
        ("not canonical", spaced),
        ("too large", large),
    ] {
        for at in [
            "user/root",
            "PA/root",
            "user/nodes/7k2m9qxa",
            "PA/nodes/9c3t6fyz",
        ] {
            let tree = mem().with(|t| t.raw(at, bytes.clone()));
            let u = U::of("read-failed", &tree);
            let opened = u.open(PA, 2_000).await;
            let start = serde_json::to_value(&opened.start).expect("json");
            assert_eq!(start, unavailable("readFailed"), "{what}, {at}");
            assert_eq!(opened.section, "", "{what}, {at}");
        }
    }
    let ok = U::of("read-ok", &mem()).open(PA, 2_000).await;
    assert_ne!(ok.start, StartMemory::not_ready());
}

/// T-M3-76 (a) (UH5, MN6): an object replaced while the daemon runs is never read as memory; what was read and checked before is still shown.
#[tokio::test(flavor = "multi_thread")]
async fn t76_a_replaced_object() {
    let node = format!("projects/{PA}/nodes/0d4vh8tr.md");
    let folder = format!("projects/{PA}/nodes");
    for (what, at, is_kept) in [
        ("blob", Some(&node), false),
        ("tree", Some(&folder), true),
        ("commit", None, false),
    ] {
        for has_looked in [true, false] {
            let row = format!("{what}, dreams have looked: {has_looked}");
            let looks = Steps::default();
            looks.hold("look");
            let own = looks.clone();
            let opts = Opts {
                dreams: svapna_dream::Seams {
                    before_file: Some(std::sync::Arc::new(move |_, _| {
                        own.pass("look");
                        None
                    })),
                    ..svapna_dream::Seams::default()
                },
                ..Opts::default()
            };
            let lab = trusted(what, &mem());
            // Without a folder of dreams there is no file to look at.
            let folder_of_dreams = lab.home.join("dreams").join("candidates");
            std::fs::create_dir_all(folder_of_dreams).expect("the folder");
            let w = W::on(lab, &opts).await;
            let mut c = w.client().await;
            let chat = w.chat(&mut c, "pa").await;
            until("the first look", || !looks.log().is_empty()).await;
            if has_looked {
                looks.release();
                // It waits for the start's look, which reads memory's whole tree.
                let nothing = serde_json::json!({ "itemId": "w0000099" });
                let r = c.call("pending.drop", nothing).await;
                assert!(r.get("result").is_some(), "{row}: {r}");
            }
            let live = w.head();
            let lab = w.lab();
            let good = at.map_or(live.0, |at| lab.id_at(live, at));
            lab.put_in_place_of(good, lab.object("blob", b"NODE-TEXT-FAULT"));
            // The reader's processes end, so only what it keeps itself can answer.
            w.repo().gc().ok();
            looks.release();
            let req = w.task(&mut c, &chat).await;
            let sm = w.sm(&chat);
            if has_looked && is_kept {
                let shown = serde_json::json!({
                    "project": ["0d4vh8tr", "9c3t6fyz"], "user": ["7k2m9qxa", "p8d2r7wc"],
                });
                assert_eq!(sm["state"], "ok", "{row}: {sm}");
                assert_eq!(sm["shown"], shown, "{row}");
                assert_eq!(slot(&req), Some(mem_in_pa()), "{row}");
            } else {
                assert_eq!(sm, unavailable("corruptObject"), "{row}");
                assert_eq!(sys(&req), prompt(), "{row}");
            }
            assert!(!req.body.to_string().contains("NODE-TEXT-FAULT"), "{row}");
            for (path, bytes) in crate::support::all_files(&w.d().chat_dir(&chat)) {
                let text = String::from_utf8_lossy(&bytes);
                assert!(!text.contains("NODE-TEXT-FAULT"), "{}", path.display());
            }
            w.stop().await;
        }
    }
}

/// PN5, PN8: memory that fails while a task runs changes nothing of that run.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_keeps_its_section() {
    let w = W::holding("lost", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let open = gate();
    let first = turn(&[call("list", &serde_json::json!({}))], "STOP");
    w.tt.push(first.with_step(0, Step::Gate(std::sync::Arc::clone(&open))));
    w.tt.push(say("ok"));
    let sent = w.d().send(&mut c, &chat, "hi").await;
    assert!(sent.get("result").is_some(), "{sent}");
    until("the request", || !w.tt.model_requests().is_empty()).await;
    std::fs::remove_dir_all(w.lab().repo().join("refs")).ok();
    open.add_permits(1);
    w.d().collect(&mut c, &chat).await;
    let requests = w.tt.model_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(sys(&requests[0]), sys(&requests[1]));
    assert_eq!(slot(&requests[1]), Some(mem_in_pa()));
    w.stop().await;
}
