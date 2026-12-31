//! Put it back: T-MCP1-28 to 31.

use std::time::Duration;

use svapna_protocol::{ToolServersFault as Fault, ToolServersState};

use crate::disk::{held_open, locked, rewrite};
use crate::h::*;

const OK: ToolServersState = ToolServersState::Ok;
const HELD: ToolServersState = ToolServersState::ChangedOutside;
const BAD: ToolServersState = ToolServersState::Unreadable;

/// A service with KEY and a program with KEY2, in a list with something written by hand.
fn noted(label: &str) -> (W, String, String) {
    let w = W::new(label);
    let one = w.add(&service("S1", SITE, Some(KEY)));
    let two = w.add(&program("S2", "npx", Vec::new(), &[("TOKEN", KEY2)]));
    w.put(&w.text().replacen("v = 1\n", &format!("v = 1\n{NOTE}"), 1));
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    (w, one, two)
}

/// T-MCP1-28: the accepted list is back to the byte, whatever stood in its place, and no key is lost.
#[test]
fn t28_put_back() {
    let (mut w, one, two) = noted("t28");
    let text = w.text();
    let entries = w.ks.entries();
    let prints = [&one, &two].map(|id| w.fingerprint(id));
    let cut = text.rfind("createdAt").expect("the last line") + 4;
    let twice = entry_of(&one, "S9", &pa(), &service_lines(SITE));
    let new = entry(9, "S9", &pa(), &program_lines("evil"));
    let command = changed(&text, &two, "\"npx\"", "\"node\"");
    for (row, new, state, fault) in [
        ("changed", Some(format!("{command}{new}")), HELD, None),
        (
            "an entry gone",
            Some(without_entry(&text, &one)),
            HELD,
            None,
        ),
        ("the file gone", None, HELD, None),
        (
            "not valid",
            Some("v = 1\n[[server\n".to_owned()),
            BAD,
            Some(Fault::NotToml),
        ),
        ("cut off", Some(text[..cut].to_owned()), BAD, None),
        ("empty", Some(String::new()), BAD, Some(Fault::Empty)),
        (
            "newer",
            Some(text.replacen("v = 1", "v = 2", 1)),
            BAD,
            Some(Fault::OtherVersion),
        ),
        (
            "an id twice",
            Some(format!("{text}{twice}")),
            BAD,
            Some(Fault::BadEntry),
        ),
    ] {
        match new {
            Some(new) => w.put(&new),
            None => w.delete_list(),
        }
        let status = w.status();
        assert_eq!(status.state, state, "{row}");
        assert_eq!(status.fault.is_some(), state == BAD, "{row}");
        if fault.is_some() {
            assert_eq!(status.fault, fault, "{row}");
        }
        assert!(status.can_put_back, "{row}");
        let _ = w.told();
        let hash = status.hash.expect("a hash");
        assert_eq!(why(w.book.put_back(&hash)), "ok", "{row}");
        assert_eq!(w.text(), text, "{row}");
        let told = w.told();
        assert_eq!(told.len(), 1, "{row}: {told:?}");
        assert_eq!((told[0].state, told[0].can_put_back), (OK, false), "{row}");
        for _ in 0..2 {
            assert_eq!(w.state(), OK, "{row}");
            assert_eq!(w.given(&one), bearer(SITE, KEY), "{row}");
            assert_eq!(w.given(&two), format!("npx | TOKEN={KEY2}"), "{row}");
            assert_eq!([&one, &two].map(|id| w.fingerprint(id)), prints, "{row}");
            assert_eq!(w.ks.entries(), entries, "{row}");
            w = w.restart();
        }
    }
}

/// T-MCP1-29: another hash than the file's puts nothing back.
#[test]
fn t29_only_what_was_shown() {
    let (w, _, two) = noted("t29");
    let text = w.text();
    let first = changed(&text, &two, "\"npx\"", "\"node\"");
    let second = changed(&text, &two, "\"npx\"", "\"bun\"");
    let bad = "v = 1\n[[server\n".to_owned();
    for (row, shown, now) in [
        ("changed again", Some(&first), Some(&second)),
        ("deleted", Some(&first), None),
        ("there again", None, Some(&second)),
        ("unreadable now", Some(&first), Some(&bad)),
    ] {
        let write = |new: Option<&String>| match new {
            Some(new) => w.put(new),
            None => w.delete_list(),
        };
        w.put(&text);
        write(shown);
        let old = w.hash();
        write(now);
        let _ = w.told();
        let before = w.disk();
        assert_eq!(why(w.book.put_back(&old)), "hashMismatch", "{row}");
        assert_eq!(w.disk(), before, "{row}");
        let told = w.told();
        assert_eq!(told.len(), 1, "{row}: the newer file is told");
        let newer = told[0].hash.clone().expect("a hash");
        assert_eq!(newer == "missing", now.is_none(), "{row}");
        assert_eq!(why(w.book.put_back(&newer)), "ok", "{row}");
        assert_eq!(w.text(), text, "{row}");
    }
    assert_eq!(why(w.book.put_back(&w.hash())), "ok", "nothing to do");
    assert_eq!(why(w.book.put_back("missing")), "hashMismatch");
}

/// T-MCP1-29: a file another program writes while it is to be put back is left as that program wrote it.
#[test]
fn t29_written_meanwhile() {
    let (w, _, two) = noted("t29b");
    let text = w.text();
    w.put(&changed(&text, &two, "\"npx\"", "\"node\""));
    let hash = w.hash();
    let newer = changed(&text, &two, "\"npx\"", "\"bun\"");
    let mut file = held_open(&w.list_path());
    let bytes = newer.clone();
    let editor = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        rewrite(&mut file, &bytes);
    });
    let outcome = w.book.put_back(&hash);
    editor.join().expect("the other program");
    assert_eq!(why(outcome), "hashMismatch");
    assert_eq!(w.text(), newer);
}

/// T-MCP1-30: with no accepted list, or a file that can't be opened, there is nothing to put back.
#[test]
fn t30_not_offered() {
    for damage in [None, Some("not JSON")] {
        let w = W::new("t30a");
        if let Some(damage) = damage {
            std::fs::write(w.record_path(), damage).expect("the record");
        }
        let list = format!("v = 1\n{}", entry(1, "S1", &pa(), &service_lines(SITE)));
        w.put(&list);
        let w = w.restart();
        let status = w.status();
        assert_eq!((status.state, status.can_put_back), (HELD, false));
        let before = w.disk();
        let refused = w.book.put_back(&status.hash.expect("a hash"));
        assert_eq!(why(refused), "notOffered");
        w.put("v = 1\n[[server\n");
        assert!(!w.status().can_put_back);
        assert_eq!(why(w.book.put_back(&w.hash())), "notOffered");
        w.put(&list);
        assert_eq!(w.disk(), before);
    }

    let (w, one, two) = noted("t30b");
    let text = w.text();
    w.put(&changed(&text, &two, "\"npx\"", "\"node\""));
    let hash = w.hash();
    let before = w.disk();
    let lock = locked(&w.list_path());
    let status = w.status();
    assert_eq!((status.state, status.can_put_back), (BAD, false));
    assert_eq!((status.fault, status.hash), (Some(Fault::CannotOpen), None));
    assert_eq!(why(w.book.put_back(&hash)), "hashMismatch");
    drop(lock);
    assert_eq!(w.disk(), before);
    assert!(w.status().can_put_back, "offered again");
    assert_eq!(why(w.book.put_back(&hash)), "ok");
    assert_eq!(w.text(), text);
    assert_eq!(w.given(&one), bearer(SITE, KEY));
}

/// T-MCP1-30 (R7): an accepted list without a server is one that can be put back.
#[test]
fn t30_an_empty_accepted_list() {
    let w = W::new("t30c");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    assert_eq!(why(w.book.remove(&id)), "ok");
    let empty = w.text();
    w.put(&format!(
        "{empty}{}",
        entry(1, "S1", &pa(), &service_lines(SITE))
    ));
    assert!(w.status().can_put_back);
    assert_eq!(why(w.book.put_back(&w.hash())), "ok");
    assert_eq!(w.text(), empty);
    assert_eq!(w.names_in(&pa()), Vec::<String>::new());
}

/// T-MCP1-31: what was done in the app while the change was held stays.
#[test]
fn t31_what_i_did_meanwhile_stays() {
    let (w, one, two) = noted("t31");
    let three = w.add(&service("S3", SITE, Some(KEY2)));
    w.put(&changed(&w.text(), &two, "\"npx\"", "\"node\""));
    assert_eq!(why(w.rename(&one, "Mine")), "ok");
    assert_eq!(why(w.book.set_on(&one, false)), "ok");
    assert_eq!(why(w.book.remove(&three)), "ok");
    assert_eq!(w.state(), HELD);
    assert_eq!(why(w.book.put_back(&w.hash())), "ok");
    let w = w.restart();
    assert_eq!(w.state(), OK);
    let shown = w.view(&one);
    assert_eq!((shown.name.as_str(), shown.on), ("Mine", false));
    assert_eq!(w.given(&two), format!("npx | TOKEN={KEY2}"));
    assert!(w.find(&three).is_none());
    assert!(w.text().contains("# by hand"));
    let names = w.ks.names();
    assert_eq!(names.len(), 4, "S1's and S2's: {names:?}");
    assert!(!names.iter().any(|name| name.contains(&three)));
}
