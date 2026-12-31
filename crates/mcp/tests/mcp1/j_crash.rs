//! A crash at every step, a file that changes or is busy while svapna writes: T-MCP1-20, 35 and 36.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use svapna_mcp::Step;
use svapna_protocol::{ToolServersFault, ToolServersState};

use crate::disk::{held_open, locked, rewrite};
use crate::h::*;

const OK: ToolServersState = ToolServersState::Ok;
const HELD: ToolServersState = ToolServersState::ChangedOutside;
const BAD: ToolServersState = ToolServersState::Unreadable;

/// The steps after which the list has its new bytes.
fn is_written(step: Step) -> bool {
    matches!(step, Step::ListWritten | Step::Done | Step::Dropped)
}

fn holds(w: &W, key: &str) -> bool {
    !w.ks.holding(key).is_empty()
}

/// A second start finds nothing more to do.
fn settled(w: W) {
    let now = w.disk();
    assert_eq!(w.restart().disk(), now);
}

fn one_server(label: &str) -> (W, String) {
    let w = W::new(label);
    let id = w.add(&service("S1", SITE, Some(KEY)));
    (w, id)
}

/// T-MCP1-20, 35 a and b: an add cut off at any step is there with its whole key, or not at all.
#[test]
fn t20_a_crash_while_adding() {
    let (w, one) = one_server("t20a");
    let images = w.images(|w| {
        let _ = w.add(&service("S2", SITE, Some(KEY2)));
    });
    let two = w.book.servers(&pa()).remove(1).0;
    assert_eq!(images.len(), 5, "every step");
    for image in images {
        let step = image.step;
        let w = image.start();
        assert_eq!(w.state(), OK, "{step:?}");
        assert_eq!(w.given(&one), bearer(SITE, KEY), "{step:?}");
        if is_written(step) {
            assert_eq!(w.given(&two), bearer(SITE, KEY2), "{step:?}");
        } else {
            assert_eq!(w.names_in(&pa()), ["S1"], "{step:?}");
            assert!(!holds(&w, KEY2), "{step:?}: a key without a server");
        }
        settled(w);
    }
}

/// T-MCP1-20, 35 a and b: an edit cut off gives the old or the new server, never the new address with the old key.
#[test]
fn t20_a_crash_while_editing() {
    let (w, id) = one_server("t20b");
    let far = "https://other.example.test/mcp";
    let images = w.images(|w| {
        assert_eq!(why(w.edit(&id, &service("S1", far, Some(KEY2)))), "ok");
    });
    assert_eq!(images.len(), 5, "every step");
    for image in images {
        let step = image.step;
        let w = image.start();
        assert_eq!(w.state(), OK, "{step:?}");
        let is_new = is_written(step);
        let want = if is_new {
            bearer(far, KEY2)
        } else {
            bearer(SITE, KEY)
        };
        assert_eq!(w.given(&id), want, "{step:?}");
        assert_eq!(
            (holds(&w, KEY), holds(&w, KEY2)),
            (!is_new, is_new),
            "{step:?}"
        );
        settled(w);
    }
}

/// T-MCP1-20, 35 b and d: a remove cut off leaves the server with its key or neither, with the file missing too.
#[test]
fn t20_a_crash_while_removing() {
    for is_missing in [false, true] {
        let (w, id) = one_server("t20c");
        let other = w.add(&service("S2", SITE, Some(KEY2)));
        if is_missing {
            w.delete_list();
        }
        let images = w.images(|w| assert_eq!(why(w.book.remove(&id)), "ok"));
        for image in images {
            let row = format!("{:?}, file missing: {is_missing}", image.step);
            let is_gone = is_missing || is_written(image.step);
            let w = image.start();
            assert_eq!(w.state(), if is_missing { HELD } else { OK }, "{row}");
            let want = if is_gone {
                "offOrGone".to_owned()
            } else {
                bearer(SITE, KEY)
            };
            assert_eq!(w.given(&id), want, "{row}");
            assert_eq!(holds(&w, KEY), !is_gone, "{row}");
            assert_eq!(w.given(&other), bearer(SITE, KEY2), "{row}");
            assert_eq!(w.list_path().exists(), !is_missing, "{row}");
            settled(w);
        }
    }
}

/// The images of S1 getting KEY2 in place of KEY, with the list before and after.
fn new_key(label: &str, step: Step) -> (Image, String, String, String) {
    let (w, id) = one_server(label);
    let old = w.text();
    let images = w.images(|w| {
        let sent = service("S1", SITE, Some(KEY2));
        assert_eq!(why(w.edit(&id, &sent)), "ok");
    });
    let new = w.text();
    (image_at(images, step), id, old, new)
}

/// T-MCP1-35 c: a crash after the list was written, and an edit by hand before the start: held, and the new key stays.
#[test]
fn t35_a_crash_and_an_edit_by_hand() {
    let (image, id, _, new) = new_key("t35c", Step::ListWritten);
    let by_hand = changed(&new, &id, "name = \"S1\"", "name = \"Mine\"");
    image.put(&by_hand);
    let w = image.start();
    assert_eq!(w.state(), HELD);
    assert_eq!(w.text(), by_hand);
    assert!(holds(&w, KEY) && holds(&w, KEY2), "both are named");
    assert_eq!(w.given(&id), bearer(SITE, KEY), "the accepted list counts");
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    assert_eq!(w.given(&id), bearer(SITE, KEY2));
    assert_eq!(w.view(&id).name, "Mine");
    assert!(!holds(&w, KEY));
    settled(w);
}

/// T-MCP1-35 e: while the file is unreadable nothing is deleted, and once it is good the change is finished or dropped without a restart.
#[test]
fn t35_an_unreadable_file_at_the_start() {
    for (step, bytes_are_new) in [
        (Step::ValuesKept, false),
        (Step::ListWritten, true),
        (Step::ListWritten, false),
    ] {
        for bad in ["v = 1\n[[server\n", "", "v = 2\n"] {
            let (image, id, old, new) = new_key("t35e", step);
            let entries = image.ks.entries();
            image.put(bad);
            let w = image.start();
            assert_eq!(w.state(), BAD, "{step:?}");
            assert_eq!(w.given(&id), "unreadable");
            assert_eq!(w.text(), bad);
            assert_eq!(w.ks.entries(), entries, "nothing is deleted");
            w.put(if bytes_are_new { &new } else { &old });
            assert_eq!(w.state(), OK, "{step:?}");
            let key = if bytes_are_new { KEY2 } else { KEY };
            assert_eq!(w.given(&id), bearer(SITE, key), "{step:?}");
            let kept = (holds(&w, KEY), holds(&w, KEY2));
            assert_eq!(kept, (!bytes_are_new, bytes_are_new), "{step:?}");
            settled(w);
        }
    }
}

/// T-MCP1-35 f: a list or a record that can't be opened at the start deletes nothing, and is read once it can.
#[test]
fn t35_a_locked_file_at_the_start() {
    for is_record in [false, true] {
        let (image, id, _, _) = new_key("t35f", Step::ListWritten);
        let entries = image.ks.entries();
        let path = if is_record {
            svapna_store::layout::tool_servers_record_path(&image.root.path)
        } else {
            image.list_path()
        };
        let lock = locked(&path);
        let w = image.start();
        let status = w.status();
        assert_eq!(status.state, BAD, "the record: {is_record}");
        assert_eq!(status.fault, Some(ToolServersFault::CannotOpen));
        assert_eq!((status.hash, status.can_put_back), (None, false));
        assert_eq!(w.given(&id), "unreadable");
        assert_eq!(w.ks.entries(), entries, "nothing is deleted");
        drop(lock);
        assert_eq!(w.state(), OK, "the record: {is_record}");
        assert_eq!(w.given(&id), bearer(SITE, KEY2));
        assert!(!holds(&w, KEY));
        settled(w);
    }
}

/// S1 with KEY, S2, and the list with S2's command changed outside.
fn outside(label: &str) -> (W, String, String) {
    let (w, one) = one_server(label);
    let two = w.add(&program("S2", "npx", Vec::new(), &[]));
    let outside = changed(&w.text(), &two, "\"npx\"", "\"node\"");
    (w, one, outside)
}

/// T-MCP1-36: a change from outside between svapna's look and its write is kept, and the app's change is given up.
#[test]
fn t36_the_file_changes_meanwhile() {
    for is_add in [true, false] {
        let (w, one, outside) = outside("t36a");
        let (path, text) = (w.list_path(), outside.clone());
        w.at_first(Step::ValuesKept, move || {
            std::fs::write(path, text).expect("write the list");
        });
        let outcome = if is_add {
            w.book
                .add(&pa(), &service("S3", SITE, Some(KEY2)))
                .map(drop)
        } else {
            w.edit(&one, &service("S1", SITE, Some(KEY2)))
        };
        assert_eq!(why(outcome), "held", "an add: {is_add}");
        assert_eq!(w.text(), outside);
        assert_eq!(w.state(), HELD);
        assert_eq!(w.names_in(&pa()), ["S1", "S2"]);
        assert_eq!(w.given(&one), bearer(SITE, KEY));
        assert!(!holds(&w, KEY2), "the new key is gone again");
        settled(w);
    }
}

/// T-MCP1-36 (R4): off and remove start again when the file changes under them, three times at most.
#[test]
fn t36_off_and_remove_start_again() {
    for is_remove in [true, false] {
        for times in [1, 2, 3] {
            let (w, one, outside) = outside("t36b");
            let (path, text) = (w.list_path(), outside.clone());
            let tries = AtomicUsize::new(0);
            w.at_each(move |step| {
                if step == Step::ValuesKept {
                    let n = tries.fetch_add(1, Ordering::SeqCst);
                    if n < times {
                        std::fs::write(&path, format!("{text}# {n}\n")).expect("write");
                    }
                }
            });
            let row = format!("remove: {is_remove}, changed {times} times");
            let last = format!("{outside}# {}\n", times - 1);
            let outcome = if is_remove {
                w.book.remove(&one)
            } else {
                w.book.set_on(&one, false)
            };
            if times == 3 {
                assert_eq!(why(outcome), "held", "{row}");
                assert_eq!(w.text(), last, "{row}");
                assert_eq!(w.given(&one), bearer(SITE, KEY), "{row}");
                continue;
            }
            assert_eq!(why(outcome), "ok", "{row}");
            assert_eq!(w.given(&one), "offOrGone", "{row}");
            assert_eq!(w.state(), HELD, "{row}");
            let text = w.text();
            assert!(text.contains("\"node\""), "{row}: {text}");
            assert!(
                text.contains(&format!("# {}\n", times - 1)),
                "{row}: {text}"
            );
        }
    }
}

/// T-MCP1-36: another program has the list open while svapna wants to replace it, writes it and lets go.
#[test]
fn t36_an_editor_writes_while_svapna_waits() {
    for is_add in [true, false] {
        let (w, one, outside) = outside("t36c");
        let mut file = held_open(&w.list_path());
        let text = outside.clone();
        w.at_first(Step::ValuesKept, move || {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                rewrite(&mut file, &text);
                std::thread::sleep(Duration::from_millis(100));
            });
        });
        let outcome = if is_add {
            w.book
                .add(&pa(), &service("S3", SITE, Some(KEY2)))
                .map(drop)
        } else {
            w.edit(&one, &service("S1", SITE, Some(KEY2)))
        };
        assert_eq!(why(outcome), "held", "an add: {is_add}");
        assert_eq!(w.text(), outside, "the other program's text stays");
        assert_eq!(w.state(), HELD);
        assert_eq!(w.given(&one), bearer(SITE, KEY));
        assert!(!holds(&w, KEY2));
    }
}

/// T-MCP1-36: a list that is only held open: the change waits for it, or fails and changes nothing.
#[test]
fn t36_a_busy_file() {
    let (w, one, _) = outside("t36d");
    let file = held_open(&w.list_path());
    w.at_first(Step::ValuesKept, move || {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(file);
        });
    });
    assert_eq!(why(w.rename(&one, "Mine")), "ok");
    assert_eq!(w.view(&one).name, "Mine");

    let (list, _, entries) = w.disk();
    let file = held_open(&w.list_path());
    let edited = w.edit(&one, &service("Mine", SITE, Some(KEY2)));
    assert_eq!(why(edited), "store");
    assert_eq!(why(w.book.remove(&one)), "store");
    drop(file);
    let now = w.disk();
    assert_eq!((now.0, now.2), (list, entries));
    assert_eq!(w.state(), OK);
    assert_eq!(w.given(&one), bearer(SITE, KEY));
    let edited = w.edit(&one, &service("Mine", SITE, Some(KEY2)));
    assert_eq!(why(edited), "ok");
    assert_eq!(w.given(&one), bearer(SITE, KEY2));
    settled(w);
}

/// T-MCP1-36 (R6, step 1): a record that can't be written stops the change before anything else is.
#[test]
fn t36_a_record_that_cant_be_written() {
    let (w, one) = one_server("t36e");
    let before = w.disk();
    let hash = w.view(&one).hash;
    let lock = locked(&w.record_path());
    let edited = w.book.edit(&one, &hash, &service("S1", SITE, Some(KEY2)));
    assert_eq!(why(edited), "store");
    drop(lock);
    assert_eq!(w.disk(), before);
    assert_eq!(w.given(&one), bearer(SITE, KEY));
    settled(w);
}
