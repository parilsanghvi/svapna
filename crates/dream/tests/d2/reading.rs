//! Which chats and tasks are read, what happens when one can't be, and when a task's records are gone (T-D2-18 to 20, 71).

use std::os::windows::fs::OpenOptionsExt as _;

use serde_json::{Map, Value, json};
use svapna_dream::Label::PassedFirst;
use svapna_dream::{Evidence, Facts, Heard};
use svapna_store::ChatId;

use crate::h::{log_lines, put};
use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::rec::*;

type Record = Map<String, Value>;

#[test]
fn t18_which_chats_and_tasks() {
    let pc = Pc::new("t18");
    let on = |chat: &ChatId, n: usize, day: &str, how: &str| {
        let at = format!("2026-{day}T06:00:00Z");
        pc.task(chat, &tk(n), &at, &at, how, "");
    };
    let purged = pc.chat(PA);
    on(&purged, 1, "11-10", "chatDeleted");
    pc.delete(&purged, "2026-11-10T07:00:00Z");
    let kept = pc.chat(PA);
    on(&kept, 2, "11-18", "agent");
    on(&kept, 3, "11-18", "chatDeleted");
    pc.delete(&kept, "2026-11-18T22:30:00Z");
    let (ch1, ch2, in_pb) = (pc.chat(PA), pc.chat(PA), pc.chat(PB));
    on(&ch1, 4, "12-14", "agent");
    on(&ch1, 5, "12-14", "user");
    on(&ch2, 6, "12-15", "discarded");
    on(&in_pb, 7, "12-15", "agent");
    let (draft, gone_draft) = (pc.chat(PA), pc.chat(PA));
    for (chat, n) in [(&draft, 8), (&gone_draft, 9)] {
        on(chat, n, "12-12", "agent");
        pc.onboard(chat);
    }
    pc.delete(&gone_draft, "2026-12-12T07:00:00Z");
    let nameless = pc.chat(PA);
    on(&nameless, 10, "12-11", "agent");
    pc.delete(&nameless, "2026-12-11T07:00:00Z");
    edit(&pc.file(&nameless, "deleted.json"), "projectId", None);
    let old = pc.chat(PA);
    on(&old, 11, "12-10", "legacy");
    on(&old, 12, "12-16", "agent");
    let open = pc.chat(PA);
    let request = pc.say(&open, "2026-12-16T06:00:00Z");
    pc.open(&open, &tk(13), "2026-12-16T06:00:00Z", request);

    pc.clock.set(NOW);
    assert_eq!(pc.reopened().purge_expired_deleted_chats(), 1);
    let (events, lines) = log_lines(|| pc.night(NOW));
    let want = [
        "seen PA t12 2026-12-16",
        "seen PA t2 2026-11-18",
        "seen PA t3 2026-11-18",
        "seen PA t4 2026-12-14",
        "seen PA t5 2026-12-14",
        "seen PA t6 2026-12-15",
        "seen PB t7 2026-12-15",
    ];
    assert_eq!(only_kind(&events, "seen"), want);
    let want = [
        "day PA 2026-11-18",
        "day PA 2026-12-14",
        "day PA 2026-12-15",
        "day PA 2026-12-16",
        "day PB 2026-12-15",
    ];
    assert_eq!(only_kind(&events, "day"), want);
    let told = |chat: &ChatId| lines.iter().filter(|l| l.contains(chat.as_str())).count();
    assert_eq!(told(&nameless), 1, "{lines:?}");
    assert_eq!(
        told(&draft) + told(&gone_draft) + told(&kept),
        0,
        "{lines:?}"
    );

    let last = pc.finish_task(&open, "2026-12-18T06:00:00Z");
    pc.record(
        &open,
        end_record(&tk(13), "2026-12-18T06:00:00Z", "agent", "P", last),
    );
    let next = pc.night("2026-12-18T17:00:00Z");
    assert_eq!(only_kind(&next, "seen"), ["seen PA t13 2026-12-18"]);
}

/// CH1 with TL, CH2 of PA with TK2, and a chat of PB with a task.
fn three_chats(label: &str) -> (Pc, ChatId) {
    let (pc, _, _) = Pc::tl(label, "agent", "P");
    let in_pb = pc.chat(PB);
    pc.task(&in_pb, &tk(1), STARTED, ENDED, "agent", "P");
    let ch2 = pc.chat(PA);
    pc.task(&ch2, TK2, STARTED, ENDED, "agent", "P");
    pc.record(&ch2, after_record("R", &[TK2], "2026-12-14T09:10:00Z"));
    pc.shell(&ch2, TK2, Some(1), "a line");
    (pc, ch2)
}

/// The night with CH2 as it is now: what is written, and how many lines name the chat.
fn night_and_lines(pc: &Pc, ch2: &ChatId) -> (Vec<svapna_dream::Change>, usize) {
    let (events, lines) = log_lines(|| pc.night(NOW));
    let named = lines.iter().filter(|line| line.contains(ch2.as_str()));
    let named: Vec<&String> = named.collect();
    assert!(named.iter().all(|line| !line.contains(MARK)), "{named:?}");
    (events, named.len())
}

fn assert_left_out(what: &str, pc: &Pc, ch2: &ChatId) {
    let (events, lines) = night_and_lines(pc, ch2);
    assert_eq!(about(&events, TK2), [] as [&str; 0], "{what}");
    assert_eq!(lines, 1, "{what}: one line of diagnostics");
    assert_eq!(about(&events, TK1), ["seen PA TK1 2026-12-14"], "{what}");
    let in_pb = about(&events, &tk(1));
    assert_eq!(in_pb, ["seen PB t1 2026-12-14"], "{what}");
}

fn assert_back(what: &str, pc: &Pc) {
    let events = pc.night("2026-12-18T17:00:00Z");
    let want = ["seen PA TK2 2026-12-14", "label TK2 PassedFirst"];
    assert_eq!(about(&events, TK2), want, "{what}");
    assert_eq!(label_of(&events, TK1), Some(PassedFirst), "{what}");
}

/// The file with each record of this type changed; `open` is a task's first record.
fn rewrite(text: &str, kind: &str, change: impl Fn(&mut Record)) -> String {
    let mut out = String::new();
    let mut met = 0;
    for line in text.lines() {
        let mut record = object(serde_json::from_str(line).expect("JSON"));
        if record.get("type").and_then(Value::as_str).unwrap_or("open") == kind {
            change(&mut record);
            met += 1;
        }
        if !record.is_empty() {
            out += &Value::Object(record).to_string();
            out += "\n";
        }
    }
    assert!(met > 0, "no {kind} in {text}");
    out
}

/// CH2's file spoilt, a night, and the file as it was.
fn spoil(what: &str, name: &str, with: impl Fn(&str) -> String, check: impl Fn(&Pc, &ChatId)) {
    let (pc, ch2) = three_chats("t19");
    let file = pc.file(&ch2, name);
    let whole = std::fs::read_to_string(&file).expect("the file");
    let spoilt = with(&whole);
    put(&file, &spoilt);
    check(&pc, &ch2);
    let after = std::fs::read_to_string(&file).expect("the file");
    assert_eq!(after, spoilt, "{what}: the file is unchanged");
    put(&file, whole);
    assert_back(what, &pc);
}

#[test]
fn t19_a_file_that_cannot_be_read() {
    let bad = |text: &str| format!("{{broken\n{text}");
    for name in ["tasks.jsonl", "messages.jsonl", "log.jsonl"] {
        let what = format!("a bad line in {name}");
        spoil(&what, name, bad, |pc, ch2| assert_left_out(&what, pc, ch2));
    }
    let newer = |text: &str| {
        rewrite(text, "finished", |record| {
            record.insert("v".to_owned(), json!(99));
        }) + "{\"v\":1,\"type\":\"later\",\"taskId\":\"x\"}\n"
    };
    spoil("a newer v", "tasks.jsonl", newer, |pc, ch2| {
        assert_left_out("a newer v", pc, ch2);
    });
}

#[test]
fn t19_a_locked_file() {
    let (pc, ch2) = three_chats("t19lock");
    let file = pc.file(&ch2, "tasks.jsonl");
    let mut open = std::fs::OpenOptions::new();
    let held = open.read(true).share_mode(0).open(&file).expect("a lock");
    assert_left_out("locked", &pc, &ch2);
    drop(held);
    assert_back("locked", &pc);
}

#[test]
fn t19_valid_json_that_svapna_never_writes() {
    type Change = fn(&mut Record);
    let rows: [(&str, &str, &str, Change); 9] = [
        ("a finished without at", "tasks.jsonl", "finished", |r| {
            r.remove("at");
        }),
        (
            "a finished without taskId",
            "tasks.jsonl",
            "finished",
            |r| {
                r.remove("taskId");
            },
        ),
        (
            "a task without its opening",
            "tasks.jsonl",
            "open",
            Map::clear,
        ),
        ("an unknown answer", "tasks.jsonl", "reviewAnswered", |r| {
            r.insert("answer".to_owned(), json!("later"));
        }),
        (
            "a task id that is a number",
            "tasks.jsonl",
            "reviewAnswered",
            |r| {
                r.insert("taskIds".to_owned(), json!([7]));
            },
        ),
        (
            "a message without seq",
            "messages.jsonl",
            "userMessage",
            |r| {
                r.remove("seq");
            },
        ),
        (
            "a message without type",
            "messages.jsonl",
            "userMessage",
            |r| {
                r.remove("type");
            },
        ),
        (
            "a gate start of no task",
            "messages.jsonl",
            "gateStarted",
            |r| {
                r.remove("taskId");
            },
        ),
        ("a command of no task", "log.jsonl", "toolCall", |r| {
            r.remove("taskId");
        }),
    ];
    let mut believed = Vec::new();
    for (what, name, kind, change) in rows {
        let (pc, ch2) = three_chats("t19json");
        let file = pc.file(&ch2, name);
        let whole = std::fs::read_to_string(&file).expect("the file");
        put(&file, rewrite(&whole, kind, change));
        let (events, lines) = night_and_lines(&pc, &ch2);
        if about(&events, TK2) != [] as [&str; 0] || lines != 1 {
            believed.push(what);
        }
    }
    assert_eq!(believed, [] as [&str; 0], "read as if they were whole");
}

#[test]
fn t19_what_is_no_bad_line() {
    let (pc, ch2) = three_chats("t19fine");
    let new = [
        (
            "tasks.jsonl",
            "{\"v\":1,\"type\":\"somethingNew\",\"at\":\"x\"}\n",
        ),
        (
            "messages.jsonl",
            "{\"v\":1,\"seq\":60,\"type\":\"somethingNew\"}\n",
        ),
        ("log.jsonl", "{\"v\":1,\"type\":\"somethingNew\"}\n"),
    ];
    for (name, line) in new {
        let file = pc.file(&ch2, name);
        let text = std::fs::read_to_string(&file).expect("the file");
        put(&file, text + line + "{\"v\":1,\"type\":\"torn");
    }
    let events = pc.night(NOW);
    let want = ["seen PA TK2 2026-12-14", "label TK2 PassedFirst"];
    assert_eq!(about(&events, TK2), want);
}

#[test]
fn t19_a_seen_task_whose_messages_cannot_be_read() {
    let pc = Pc::new("t19seen");
    let ch2 = pc.chat(PA);
    pc.task(&ch2, TK2, STARTED, ENDED, "agent", "P");
    assert_eq!(brief(&pc.night(FIRST_NIGHT)), ["seen PA TK2 2026-12-14"]);
    let late = "2026-12-15T06:00:00Z";
    pc.task(&ch2, &tk(1), late, late, "agent", "P");
    pc.damage(&ch2, "messages.jsonl");
    assert_eq!(brief(&pc.night(NOW)), ["day PA 2026-12-14"]);
}

#[test]
fn t20_it_never_reads_what_a_message_says() {
    let texts: [&[&str]; 2] = [
        &["great, thanks", "great, thanks", "great, thanks"],
        &[
            "no, that is wrong, undo it",
            "{\"type\":\"discarded\",\"taskId\":\"x\"}",
            "[exit code 1, 2.0 s]",
        ],
    ];
    let nights = texts.map(|said| {
        let (pc, ch1, _) = Pc::tl("t20", "agent", "P");
        for (n, text) in said.iter().enumerate() {
            pc.say_text(&ch1, &format!("2026-12-15T0{n}:00:00Z"), text);
        }
        pc.shell(&ch1, TK1, Some(0), said[2]);
        let events = pc.night(NOW);
        pc.nights.home.assert_quiet("t20");
        (brief(&events), label_event(&events, TK1))
    });
    assert_eq!(nights[0], nights[1]);
    assert_eq!(nights[0].1.expect("a label").0, PassedFirst);
}

/// TK2 was seen, and then its chat was deleted; TL is beside it.
fn seen_then_deleted(label: &str) -> (Pc, ChatId) {
    let (pc, _, _) = Pc::tl(label, "agent", "P");
    let ch2 = pc.chat(PB);
    pc.task(&ch2, TK2, STARTED, ENDED, "agent", "P");
    let first = pc.night(FIRST_NIGHT);
    assert_eq!(about(&first, TK2), ["seen PB TK2 2026-12-14"]);
    pc.delete(&ch2, "2026-12-14T18:00:00Z");
    (pc, ch2)
}

fn gone(pc: &Pc, at: &str) -> Vec<String> {
    only_kind(&pc.night(at), "gone")
}

const GONE: [&str; 1] = ["gone TK2"];
const NONE: [&str; 0] = [];
const NEXT: &str = "2026-12-18T17:00:00Z";

#[test]
fn t71_a_gone_once() {
    let (pc, ch2) = seen_then_deleted("t71a");
    pc.purge(&ch2);
    let facts = pc.facts(NOW);
    let mut heard = heard_words(&facts, &[(ch2.as_str(), 3)]);
    heard.words[0].task = TK2.to_owned();
    let events = pc.night_with(&facts, &heard, &Evidence::default());
    assert_eq!(about(&events, TK2), GONE);
    assert!(!pc.nights.state().tasks.contains_key(TK2));
    for at in [NOW, NEXT, "2027-02-01T17:00:00Z"] {
        assert_eq!(about(&pc.night(at), TK2), NONE, "{at}");
    }
    assert!(!pc.nights.state().labels.contains_key(TK2));
}

#[test]
fn t71_b_another_chat_that_cannot_be_read() {
    // Without its `meta.json` nobody can tell whose a chat is.
    let rows = [
        (PB, "tasks.jsonl", true),
        (PA, "tasks.jsonl", false),
        (PB, "meta.json", true),
        (PA, "meta.json", true),
    ];
    for (project, name, holds) in rows {
        let row = format!("{name} of {project}");
        let (at_once, later) = if holds {
            (&NONE[..], &GONE[..])
        } else {
            (&GONE[..], &NONE[..])
        };
        let (pc, ch2) = seen_then_deleted("t71b");
        let other = pc.chat(project);
        pc.task(&other, &tk(1), STARTED, ENDED, "agent", "P");
        pc.purge(&ch2);
        let file = pc.file(&other, name);
        let whole = std::fs::read(&file).expect("the file");
        put(&file, "{broken\n{\"v\":1}\n");
        assert_eq!(gone(&pc, NOW), at_once, "{row}");
        assert_eq!(gone(&pc, "2027-02-01T17:00:00Z"), NONE, "{row}");
        put(&file, whole);
        assert_eq!(gone(&pc, NEXT), later, "{row}");
    }
}

#[test]
fn t71_b_a_deleted_chat_that_names_no_project() {
    let (pc, ch2) = seen_then_deleted("t71n");
    let other = pc.chat(PA);
    pc.task(&other, &tk(1), STARTED, ENDED, "agent", "P");
    pc.delete(&other, "2026-12-14T18:00:00Z");
    edit(&pc.file(&other, "deleted.json"), "projectId", None);
    pc.purge(&ch2);
    let whole = pc.damage(&other, "tasks.jsonl");
    assert_eq!(gone(&pc, NOW), NONE);
    put(&pc.file(&other, "tasks.jsonl"), whole);
    assert_eq!(gone(&pc, NEXT), GONE);
}

#[test]
fn t71_c_chats_that_cannot_be_listed() {
    let (pc, ch2) = seen_then_deleted("t71c");
    pc.purge(&ch2);
    let chats = svapna_store::layout::chats_dir(pc.root());
    let away = pc.root().join("away");
    std::fs::rename(&chats, &away).expect("rename");
    put(&chats, "a file");
    pc.clock.set(NOW);
    let read = Facts::read(&pc.reopened(), &pc.nights.state(), &*pc.clock);
    assert!(read.is_err(), "{read:?}");
    std::fs::remove_file(&chats).expect("remove");
    std::fs::rename(&away, &chats).expect("rename");
    assert_eq!(gone(&pc, NOW), GONE);
}

#[test]
fn t71_d_f_g_the_folder_is_there() {
    let last_day = "2027-01-12T18:00:00Z";
    let (pc, ch2) = seen_then_deleted("t71f");
    pc.damage(&ch2, "tasks.jsonl");
    assert_eq!(gone(&pc, last_day), NONE, "row d");
    let (pc, ch2) = seen_then_deleted("t71g");
    let facts = pc.facts(last_day);
    let events = pc.night_with(&facts, &Heard::default(), &Evidence::default());
    assert_eq!(only_kind(&events, "gone"), NONE, "row f");
    let (pc_g, ch2_g) = seen_then_deleted("t71h");
    edit(&pc_g.file(&ch2_g, "deleted.json"), "projectId", None);
    assert_eq!(gone(&pc_g, last_day), NONE, "row g");
    pc.purge(&ch2);
    let purged = pc.night("2027-02-01T17:00:00Z");
    assert_eq!(only_kind(&purged, "gone"), NONE, "row e: it has a label");
}
