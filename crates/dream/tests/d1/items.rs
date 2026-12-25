//! Candidates and waiting instructions (T-D1-29 to 31).

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::json;
use svapna_dream::{By, Change, DreamError, ItemStore, Recovery, Status, Trigger};
use svapna_memory::Scope;

use crate::h::*;
use crate::lab::*;

const BOTH: [ItemStore; 2] = [ItemStore::Candidates, ItemStore::Pending];

/// Applies the list, then applies it again, which must change no byte.
fn twice(home: &Home, w: &World, what: &str, list: &[Change]) {
    w.change(By::User, |_| list.to_vec())
        .unwrap_or_else(|e| panic!("{what}: {e}"));
    let now = home.snap();
    w.seam.take();
    w.change(By::User, |_| list.to_vec())
        .unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_eq!(home.snap(), now, "{what}: twice is once");
    let state = w.read().expect("read");
    assert_eq!(
        home.open_no_git().read().expect("read"),
        state,
        "{what}: after a restart"
    );
}

#[test]
fn t29_put_remove_and_the_last_item() {
    let home = Home::bare("items");
    let w = home.open_no_git();
    let mut want = Texts::new();
    for store in BOTH {
        let folder = if store == ItemStore::Candidates {
            "candidates"
        } else {
            "pending"
        };
        let put = |scope: Scope, id: &str| put_item(store, scope, id, id);
        let gone = |scope: Scope, id: &str| remove_item(store, scope, id);
        let name = |scope: &str| format!("{folder}/{scope}.json");
        let (a, user) = (name(crate::nodes::PA), name("user"));

        twice(
            &home,
            &w,
            "out of order",
            &[put(pa(), C3), put(pa(), C1), put(pa(), C2)],
        );
        want.insert(a.clone(), items_text(&[C1, C2, C3]));
        assert_eq!(home.files(), want, "ids in byte order");

        let many = json!({ "chats": [CH2], "extra": 1, "id": C2, "text": "old" });
        let few = json!({ "chats": [], "id": C2 });
        let whole = |item: serde_json::Value| Change::Put {
            store,
            scope: pa(),
            id: node_id(C2),
            item: object(item),
        };
        twice(&home, &w, "more fields", &[whole(many)]);
        twice(&home, &w, "fewer fields", &[whole(few)]);
        let bare = format!("\"{C2}\":{{\"chats\":[],\"id\":\"{C2}\"}}");
        assert!(
            home.text(&a).contains(&bare),
            "the old fields are gone: {}",
            home.text(&a)
        );

        twice(&home, &w, "one goes", &[gone(pa(), C2)]);
        want.insert(a.clone(), items_text(&[C1, C3]));
        assert_eq!(home.files(), want);
        let before = home.snap();
        twice(
            &home,
            &w,
            "one that isn't there",
            &[gone(pa(), C4), gone(pb(), C4)],
        );
        assert_eq!(home.snap(), before, "nothing to remove");

        let list = [
            put(pa(), C5),
            gone(pa(), C5),
            gone(pa(), C1),
            put(pa(), C1),
            put(Scope::User, C1),
        ];
        w.change(By::User, |_| list.to_vec())
            .expect("both in one list");
        want.insert(user.clone(), items_text(&[C1]));
        assert_eq!(home.files(), want, "the list's order counts");

        twice(
            &home,
            &w,
            "the last ones",
            &[gone(pa(), C1), gone(pa(), C3)],
        );
        want.remove(&a);
        assert_eq!(home.files(), want, "the file goes with its last item");
        twice(&home, &w, "made again", &[put(pa(), C4)]);
        want.insert(a, items_text(&[C4]));
        assert_eq!(home.files(), want);
    }
    assert!(!home.has("ledger.jsonl"), "no event, no ledger");
}

#[test]
fn t30_what_it_does_not_know_is_kept() {
    let home = Home::begun("unknown-fields");
    let strange = json!({
        "id": C1,
        "chats": [CH1, CH2],
        "nested": { "b": { "a": [1, { "z": null }] }, "a": true },
        "none": null,
        "empty": "",
        "scripts": "caf\u{e9} \u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947} \u{65e5}\u{672c} \u{1f642}",
        "escapes": "\u{0}\u{1f}\"\\/\n\t",
        "large": 9_007_199_254_740_993_u64,
        "larger": u64::MAX,
        "least": i64::MIN,
        "deep": [[[[[["six"]]]]]],
        "v": 7,
        "run": "x",
    });
    let store = ItemStore::Candidates;
    let strange_put = Change::Put {
        store,
        scope: pa(),
        id: node_id(C1),
        item: object(strange.clone()),
    };
    let w = home.open();
    w.change(By::User, |_| vec![strange_put]).expect("put");
    w.change(By::User, |_| {
        vec![candidate(pa(), C6), remove_item(store, pa(), C2)]
    })
    .expect("others");
    let is_same = |w: &World, what: &str| {
        let state = w.read().expect("read");
        assert_eq!(
            state.candidates[&pa()][&node_id(C1)],
            object(strange.clone()),
            "{what}"
        );
    };
    is_same(&w, "in memory");
    drop(w);
    let w = home.open();
    is_same(&w, "after a restart");
    let run = w.begin(Trigger::Now).expect("begin");
    let mut night = night(false);
    night
        .changes
        .retain(|c| !matches!(c, Change::Remove { id, .. } if *id == node_id(C1)));
    run.commit(w.at(), |_| Ok(night)).expect("commit");
    is_same(&w, "after a night");
    drop((run, w));
    is_same(&home.open_no_git(), "after a night and a restart");
}

fn bad_files() -> [(&'static str, String); 8] {
    let item = |fields: &str| format!("{{\"v\":1,\"items\":{{\"{C1}\":{fields}}}}}");
    [
        ("not JSON", "{\"v\":1,\"items\":".to_owned()),
        ("no `items`", "{\"v\":1}".to_owned()),
        ("no `id`", item("{\"chats\":[]}")),
        (
            "another id",
            item(&format!("{{\"id\":\"{C2}\",\"chats\":[]}}")),
        ),
        ("no `chats`", item(&format!("{{\"id\":\"{C1}\"}}"))),
        ("an item that isn't an object", item("7")),
        ("a key that isn't an id", items_text(&["C0000001"])),
        ("empty", String::new()),
    ]
}

#[test]
fn t31_a_damaged_items_file() {
    for name in ["candidates/PA.json", "pending/user.json"] {
        for (what, text) in bad_files() {
            let what = format!("{name}, {what}");
            let home = Home::bare_begun("bad-items");
            home.write(name, text);
            let before = home.snap();
            let w = home.open_no_git();
            assert_all_unavailable(&what, &w, &home.damaged(name));
            let elsewhere = w.change(By::User, |_| vec![candidate(pb(), C5)]);
            assert_unavailable(&what, elsewhere, &home.damaged(name));
            w.seam.assert_still(&what);
            assert_eq!(home.snap(), before, "{what}");
        }
    }
}

#[test]
fn t31_memory_goes_on_and_a_run_in_doubt_waits() {
    let home = Home::begun("bad-items-doubt");
    home.decide(false);
    let good = home.text("pending/user.json");
    home.write("pending/user.json", "{}");
    let w = home.open();
    let reason = home.damaged("pending/user.json");
    assert_unavailable("recover", w.recover(), &reason);
    let edit = w.user_edit("while dreams are damaged");
    assert_eq!(home.lab.live(), edit);
    w.reader.read_tree(edit, far()).expect("memory can be read");
    assert_unavailable("still", w.recover(), &reason);
    home.write("pending/user.json", good);
    let run = home.run().clone();
    assert_eq!(w.recover().expect("repaired"), Recovery::Applied { run });
    home.assert_after("repaired");
    assert_eq!(home.lab.live(), edit);
    assert_eq!(w.status(), Status::Ready);
}

#[test]
fn t31_a_file_changed_from_outside_is_read_again() {
    let home = Home::bare_seeded("changed-outside");
    let w = home.open_no_git();
    w.read().expect("read");
    home.write("candidates/PA.json", "{\"v\":1}");
    let seen = AtomicBool::new(false);
    let got = w.change(By::User, |_| {
        seen.store(true, Ordering::SeqCst);
        vec![candidate(pa(), C5)]
    });
    assert_unavailable(
        "damaged meanwhile",
        got,
        &home.damaged("candidates/PA.json"),
    );
    assert!(seen.load(Ordering::SeqCst));
    assert_eq!(home.text("candidates/PA.json"), "{\"v\":1}");
    home.write("candidates/PA.json", items_text(&[C1, C2, C4]));
    w.change(By::User, |_| vec![candidate(pa(), C5)])
        .expect("change");
    assert_eq!(
        home.text("candidates/PA.json"),
        items_text(&[C1, C2, C4, C5])
    );
    let got = w.change(By::User, |_| {
        vec![Change::Put {
            store: ItemStore::Candidates,
            scope: pa(),
            id: node_id("root"),
            item: item("root", "x"),
        }]
    });
    assert!(
        matches!(got, Err(DreamError::InvalidChange { .. })),
        "{got:?}"
    );
}

#[test]
fn t31_a_pending_file_changed_from_outside_is_not() {
    let home = Home::bare_seeded("pending-outside");
    let w = home.open_no_git();
    w.read().expect("read");
    for outside in ["{\"v\":1}".to_owned(), items_text(&[W1, W3])] {
        home.write("pending/PA.json", outside);
        let id = if home.text("pending/PA.json").len() > 20 {
            "w0000008"
        } else {
            "w0000007"
        };
        w.change(By::User, |_| vec![waiting(pa(), id)])
            .expect("change");
    }
    let own = items_text(&[W1, "w0000007", "w0000008"]);
    assert_eq!(
        home.text("pending/PA.json"),
        own,
        "svapna's own list (D9 C4)"
    );
}
