//! Off and remove work while a change is held; an add, an edit and on may not: T-MCP1-32, 33 and 34.

use svapna_protocol::{NewToolServer, ToolServersState};

use crate::h::*;

const HELD: ToolServersState = ToolServersState::ChangedOutside;
const FAR: &str = "https://other.example.test/mcp";

/// S1's address changed, S2's entry gone, S9 new and S3 untouched, all from outside.
fn held(label: &str) -> (W, [String; 3]) {
    let w = W::new(label);
    let ids = ["S1", "S2", "S3"].map(|name| w.add(&service(name, SITE, Some(KEY))));
    let text = without_entry(&changed(&w.text(), &ids[0], SITE, FAR), &ids[1]);
    let new = entry(9, "S9", &pa(), &program_lines("evil"));
    w.put(&format!("{text}{new}"));
    assert_eq!(w.state(), HELD);
    (w, ids)
}

/// T-MCP1-32: off counts at once and leaves the rest of the change held.
#[test]
fn t32_off_during_a_held_change() {
    let (w, ids) = held("t32a");
    let outside = w.text();
    for id in &ids {
        assert_eq!(w.given(id), bearer(SITE, KEY));
        assert_eq!(why(w.book.set_on(id, false)), "ok");
        assert_eq!(w.given(id), "offOrGone");
        assert_eq!(w.state(), HELD);
        assert_eq!(w.given(&uid(9)), "offOrGone");
    }
    let want = changed(&outside, &ids[0], "on = true", "on = false");
    let want = changed(&want, &ids[2], "on = true", "on = false");
    assert_eq!(w.text(), want, "S1 and S3 are off, and S2 isn't back");
    for (id, said) in ids.iter().zip(["held", "held", "ok"]) {
        assert_eq!(why(w.book.set_on(id, true)), said, "on is an edit");
        assert_eq!(why(w.rename(id, &format!("New {id}"))), said);
    }
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    assert!(!w.view(&ids[0]).on);
    assert!(w.find(&ids[1]).is_none());
}

/// T-MCP1-32: a removed server and its key are gone at once, and accepting doesn't bring it back.
#[test]
fn t32_remove_during_a_held_change() {
    let (w, ids) = held("t32b");
    let outside = w.text();
    for id in &ids {
        assert_eq!(why(w.book.remove(id)), "ok");
        assert_eq!(w.given(id), "offOrGone");
        assert!(!w.ks.names().iter().any(|name| name.contains(id)));
        assert_eq!(w.state(), HELD);
    }
    let want = without_entry(&without_entry(&outside, &ids[0]), &ids[2]);
    assert_eq!(w.text(), want);
    assert_eq!(w.given(&uid(9)), "offOrGone");
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    let names = w.names_in(&pa());
    assert_eq!(names, ["S9"]);
    assert_eq!(w.ks.names(), Vec::<String>::new());
    assert_eq!(why(w.book.remove(&ids[0])), "unknownServer");
}

/// T-MCP1-32 (R4): when the servers of both texts are the same again, nothing is held any more.
#[test]
fn t32_nothing_left_to_hold() {
    let w = W::new("t32c");
    let one = w.add(&service("S1", SITE, Some(KEY)));
    let two = w.add(&service("S2", SITE, Some(KEY2)));
    let text = w.text();
    w.put(&changed(&text, &one, "on = true", "on = false"));
    assert_eq!(w.state(), HELD);
    assert_eq!(why(w.book.set_on(&one, false)), "ok");
    assert_eq!(w.state(), ToolServersState::Ok);
    w.put(&without_entry(&w.text(), &two));
    assert_eq!(w.state(), HELD);
    let outside = w.text();
    assert_eq!(why(w.book.remove(&two)), "ok");
    assert_eq!(w.state(), ToolServersState::Ok);
    assert_eq!(w.text(), outside);
    let w = w.restart();
    assert_eq!(w.state(), ToolServersState::Ok);
    assert_eq!(w.ks.holding(KEY2), Vec::<String>::new());
}

/// S1 off and S2 removed while the file is missing, started anew.
fn missing(label: &str) -> (W, String, String) {
    let w = W::new(label);
    let one = w.add(&service("S1", SITE, Some(KEY)));
    let two = w.add(&service("S2", SITE, Some(KEY2)));
    w.delete_list();
    assert_eq!(w.hash(), "missing");
    assert_eq!(why(w.book.set_on(&one, false)), "ok");
    assert_eq!(w.given(&one), "offOrGone");
    assert_eq!(why(w.book.remove(&two)), "ok");
    assert_eq!(w.ks.holding(KEY2), Vec::<String>::new());
    let added = w.book.add(&pa(), &service("S3", SITE, Some(KEY2)));
    assert_eq!(why(added), "held");
    assert_eq!(why(w.rename(&one, "Mine")), "held");
    assert_eq!(why(w.book.set_on(&one, true)), "held");
    let w = w.restart();
    assert!(!w.list_path().exists());
    assert_eq!((w.state(), w.hash()), (HELD, "missing".to_owned()));
    assert_eq!(w.names_in(&pa()), ["S1"]);
    assert_eq!(w.ks.holding(KEY2), Vec::<String>::new());
    (w, one, two)
}

/// T-MCP1-33: with the file gone, off and remove count and no file is written, until it is put back.
#[test]
fn t33_the_file_is_missing() {
    let (w, one, two) = missing("t33a");
    assert_eq!(why(w.book.put_back("missing")), "ok");
    assert_eq!(w.state(), ToolServersState::Ok);
    let text = w.text();
    assert!(text.contains(&one) && !text.contains(&two), "{text}");
    assert!(!w.view(&one).on);
    assert_eq!(why(w.book.set_on(&one, true)), "ok");
    assert_eq!(w.given(&one), bearer(SITE, KEY));
}

/// T-MCP1-33 (R2, R3): with no accepted server left, a missing file is no change, and an add makes a new file.
#[test]
fn t33_no_server_left() {
    let (w, one, _) = missing("t33b");
    assert_eq!(why(w.book.remove(&one)), "ok");
    assert_eq!(w.state(), ToolServersState::Ok);
    assert!(!w.list_path().exists());
    assert_eq!(w.ks.names(), Vec::<String>::new());
    let w = w.restart();
    assert_eq!(w.state(), ToolServersState::Ok);
    let new = w.add(&service("S3", SITE, Some(KEY)));
    assert_eq!(w.given(&new), bearer(SITE, KEY));

    w.delete_list();
    assert_eq!(why(w.book.accept_change("missing")), "ok");
    assert_eq!(w.state(), ToolServersState::Ok);
    assert_eq!(w.names_in(&pa()), Vec::<String>::new());
    assert_eq!(w.ks.names(), Vec::<String>::new(), "accepted, so gone");
}

/// T-MCP1-34: a name the held change also uses is refused, so svapna never makes the file unreadable.
#[test]
fn t34_a_name_of_the_held_change() {
    let w = W::new("t34");
    let one = w.add(&service("S1", SITE, Some(KEY)));
    let theirs = w.add_in(&pb(), &service("Tickets", SITE, None));
    let new = entry(9, "Tickets", &pa(), &service_lines(SITE));
    w.put(&format!("{}{new}", w.text()));
    assert_eq!(w.state(), HELD);
    let before = w.disk();
    let added = w.book.add(&pa(), &service("tickets", SITE, Some(KEY2)));
    assert_eq!(why(added), "held");
    assert_eq!(why(w.rename(&one, "Tickets")), "held");
    let everywhere = NewToolServer {
        all_projects: true,
        ..kept(&w.view(&theirs))
    };
    assert_eq!(why(w.edit(&theirs, &everywhere)), "held");
    assert_eq!(w.disk(), before);
    assert_eq!(w.state(), HELD);
}
