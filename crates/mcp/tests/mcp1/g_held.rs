//! Changes made outside svapna: T-MCP1-21, 22, 23, 46, 48 and 49.

use svapna_mcp::Step;
use svapna_protocol::{
    NewToolServer, ToolServerChange, ToolServerChangeKind as Kind, ToolServersState,
};

use crate::env;
use crate::h::*;

const HELD: ToolServersState = ToolServersState::ChangedOutside;

/// A service with KEY and a program with KEY2.
fn pair(label: &str) -> (W, String, String) {
    let w = W::new(label);
    let one = w.add(&service("S1", SITE, Some(KEY)));
    let two = w.add(&program("S2", "npx", Vec::new(), &[("TOKEN", KEY2)]));
    (w, one, two)
}

fn kinds(changes: &[ToolServerChange]) -> Vec<(Kind, String)> {
    changes
        .iter()
        .map(|c| (c.change, c.server_id.clone()))
        .collect()
}

/// T-MCP1-21: whatever changed outside is told once and held; the accepted list stays in use.
#[test]
fn t21_an_outside_change_is_held() {
    let (w, one, two) = pair("t21");
    let off = w.add(&service("Off", SITE, None));
    assert_eq!(why(w.book.set_on(&off, false)), "ok");
    let text = w.text();
    let new = format!("{text}{}", entry(9, "S9", &pa(), &program_lines("evil")));
    let command = changed(&text, &two, "\"npx\"", "\"node\"");
    let address = changed(&text, &one, SITE, "https://other.example.test/mcp");
    let all = changed(&text, &one, "allProjects = false", "allProjects = true");
    let first = "[[server]]";
    let (head, rest) = text.split_once(first).expect("a server");
    let comment = format!("{head}# mine\n{first}{rest}");
    let (names, there) = (w.book.servers(&pa()), w.book.list(&pa()).servers);
    for (row, new, want) in [
        ("a new program", Some(new), vec![(Kind::Added, uid(9))]),
        (
            "a command",
            Some(command),
            vec![(Kind::Changed, two.clone())],
        ),
        (
            "an address",
            Some(address),
            vec![(Kind::Changed, one.clone())],
        ),
        (
            "turned on",
            Some(changed(&text, &off, "on = false", "on = true")),
            vec![(Kind::Changed, off.clone())],
        ),
        (
            "all projects",
            Some(all),
            vec![(Kind::Changed, one.clone())],
        ),
        (
            "an entry gone",
            Some(without_entry(&text, &two)),
            vec![(Kind::Removed, two.clone())],
        ),
        ("a comment", Some(comment), Vec::new()),
        (
            "the file gone",
            None,
            vec![
                (Kind::Removed, one.clone()),
                (Kind::Removed, two.clone()),
                (Kind::Removed, off.clone()),
            ],
        ),
    ] {
        w.put(&text);
        assert_eq!(w.state(), ToolServersState::Ok, "{row}");
        let _ = w.told();
        match new {
            Some(new) => w.put(&new),
            None => w.delete_list(),
        }
        assert_eq!(w.given(&one), bearer(SITE, KEY), "{row}");
        assert_eq!(w.given(&two), format!("npx | TOKEN={KEY2}"), "{row}");
        assert_eq!(w.given(&off), "offOrGone", "{row}");
        assert_eq!(w.given(&uid(9)), "offOrGone", "{row}");
        assert_eq!(why(w.book.open(&pb(), &one)), "offOrGone", "{row}");
        assert_eq!(w.book.servers(&pa()), names, "{row}");
        assert_eq!(w.book.list(&pa()).servers, there, "{row}");
        let told = w.told();
        assert_eq!(told.len(), 1, "{row}: told once");
        assert_eq!(told[0].state, HELD, "{row}");
        let changes = told[0].changes.as_ref().expect("the changes");
        assert_eq!(kinds(changes), want, "{row}");
        assert_eq!(w.status(), told[0], "{row}");
    }
}

/// T-MCP1-22: accepting covers exactly what was shown.
#[test]
fn t22_accept_what_was_shown() {
    let (w, one, two) = pair("t22");
    let text = w.text();
    w.put(&changed(&text, &two, "\"npx\"", "\"node\""));
    let shown = w.hash();
    let newer = changed(&text, &two, "\"npx\"", "\"evil\"");
    w.put(&newer);
    let _ = w.told();
    let before = w.disk();
    assert_eq!(why(w.book.accept_change(&shown)), "hashMismatch");
    assert_eq!(w.disk(), before);
    let told = w.told();
    assert_eq!(told.len(), 1, "the newer change");
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    assert_eq!(w.state(), ToolServersState::Ok);
    assert_eq!(w.given(&two), format!("evil | TOKEN={KEY2}"));
    assert_eq!(w.given(&one), bearer(SITE, KEY));
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok", "nothing to do");

    let next = changed(&text, &two, "\"npx\"", "\"bun\"");
    w.put(&next);
    let hash = w.hash();
    let (path, last) = (w.list_path(), changed(&text, &two, "\"npx\"", "\"deno\""));
    w.at_first(Step::Recorded, move || {
        std::fs::write(path, last).expect("write the list");
    });
    assert_eq!(why(w.book.accept_change(&hash)), "ok");
    assert_eq!(w.given(&two), format!("bun | TOKEN={KEY2}"));
    assert_eq!(w.state(), HELD, "the change made meanwhile waits");
}

/// T-MCP1-23: an edit in the app goes in beside the outside change and doesn't accept it.
#[test]
fn t23_an_edit_beside_a_held_change() {
    let (w, one, two) = pair("t23");
    let outside = changed(&w.text(), &two, "\"npx\"", "\"node\"");
    w.put(&outside);
    assert_eq!(why(w.rename(&one, "Mine")), "ok");
    let want = outside.replace("name = \"S1\"", "name = \"Mine\"");
    assert_eq!(w.text(), want);
    assert_eq!(w.view(&one).name, "Mine");
    let new = w.add(&service("S3", SITE, None));
    assert_eq!(w.given(&new), SITE);
    assert!(w.text().starts_with(&want));
    let status = w.status();
    assert_eq!(status.state, HELD);
    let changes = status.changes.expect("the changes");
    assert_eq!(kinds(&changes), [(Kind::Changed, two.clone())]);
    assert_eq!(w.given(&two), format!("npx | TOKEN={KEY2}"));
    let w = w.restart();
    assert_eq!(w.state(), HELD);
    assert_eq!(w.view(&one).name, "Mine");
}

/// T-MCP1-46: a held change is shown for all projects, with what accepting deletes and nothing that is hidden.
#[test]
fn t46_changes_of_all_projects() {
    let w = W::new("t46");
    let one = w.add(&service("S1", SITE, Some(KEY)));
    let mut ticked = service("S2", &format!("https://tools.example.test/s/{KEY2}"), None);
    hide(&mut ticked, true, None);
    let two = w.add(&ticked);
    let three = w.add_in(&pb(), &service("S3", SITE, Some(KEY2)));
    let four = w.add_in(&pb(), &program("S4", "npx", vec![hidden(KEY)], &[]));
    let same = w.add_in(&pb(), &service("Same", SITE, None));
    let key_three = service_values(&w.book.list(&pb()).servers[0])
        .0
        .expect("a key");

    let text = changed(
        &w.text(),
        &two,
        "https://tools.example.test/",
        "https://other.example.test/",
    );
    let text = changed(
        &text,
        &three,
        &format!("key = \"{}\"\n", key_three.value_id),
        "",
    );
    let text = changed(&text, &four, "allProjects = false", "allProjects = true");
    let unknown = svapna_store::ProjectId::parse(&uid(0xd)).expect("id");
    let new = entry(9, "S9", &unknown, &service_lines(SITE));
    w.put(&format!("{}{new}", without_entry(&text, &one)));

    let listed = w.book.list(&pb());
    let names: Vec<_> = listed.servers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["S3", "S4", "Same"], "PB's accepted ones");
    let changes = listed.status.changes.expect("the changes");
    for (id, kind, deletes_keys) in [
        (&one, Kind::Removed, true),
        (&two, Kind::Changed, false),
        (&three, Kind::Changed, true),
        (&four, Kind::Changed, false),
        (&uid(9), Kind::Added, false),
    ] {
        let change = changes
            .iter()
            .find(|c| c.server_id == *id)
            .expect("a change");
        assert_eq!(change.change, kind, "{change:?}");
        assert_eq!(change.deletes_keys, deletes_keys, "{change:?}");
        assert_eq!(change.before.is_some(), kind != Kind::Added);
        assert_eq!(change.after.is_some(), kind != Kind::Removed);
    }
    assert_eq!(changes.len(), 5, "not {same}");
    let sent = serde_json::to_string(&changes).expect("JSON");
    assert!(!sent.contains("\"state\""), "no key states in a change");
    w.swept(&[KEY, KEY2]);

    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    let of = |id: &str| {
        let names = w.ks.names();
        names.iter().filter(|name| name.contains(id)).count()
    };
    assert_eq!([&one, &two, &three, &four].map(|id| of(id)), [0, 2, 0, 2]);
}

/// T-MCP1-48: any change to a server but its switch gives it a new fingerprint.
#[test]
fn t48_a_changed_server_is_a_new_one() {
    let (mut w, one, two) = pair("t48");
    let bare = w.add(&service("Bare", SITE, None));
    let mut seen = vec![w.fingerprint(&one)];
    let mut is_new = |w: &W, row: &str| {
        let now = w.fingerprint(&one);
        assert!(!seen.contains(&now), "{row}: the same as before");
        seen.push(now);
    };
    assert_eq!(why(w.rename(&one, "Other")), "ok");
    is_new(&w, "renamed");
    assert_eq!(why(w.rename(&one, "S1")), "ok");
    is_new(&w, "changed back");
    assert_eq!(why(w.edit(&one, &service("S1", SITE, Some(KEY)))), "ok");
    is_new(&w, "the same key again");
    let everywhere = NewToolServer {
        all_projects: true,
        ..kept(&w.view(&one))
    };
    assert_eq!(why(w.edit(&one, &everywhere)), "ok");
    is_new(&w, "all projects");
    let text = w.text();
    for (row, new) in [
        (
            "accepted",
            changed(&text, &one, SITE, "https://tools.example.test/two"),
        ),
        ("accepted back", text.clone()),
    ] {
        w.put(&new);
        assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
        is_new(&w, row);
    }

    let same = w.fingerprint(&one);
    assert_eq!(why(w.book.set_on(&one, false)), "ok");
    assert_eq!(why(w.book.set_on(&one, true)), "ok");
    assert_eq!(w.fingerprint(&one), same, "off and on");
    assert_eq!(why(w.rename(&two, "Else")), "ok");
    assert_eq!(w.fingerprint(&one), same, "another server");
    w.put(&changed(&w.text(), &one, SITE, HERE));
    assert_eq!(w.fingerprint(&one), same, "held");
    assert_eq!(why(w.book.put_back(&w.hash())), "ok");
    assert_eq!(w.fingerprint(&one), same, "put back");
    w = w.restart();
    assert_eq!(w.fingerprint(&one), same, "a restart");

    let first = w.fingerprint(&bare);
    let text = w.text();
    for new in [without_entry(&text, &bare), text] {
        w.put(&new);
        assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    }
    assert_ne!(w.fingerprint(&bare), first, "removed and written back");
}

/// T-MCP1-49: without a record that can be used nothing is accepted, and nothing is lost.
#[test]
fn t49_without_the_record() {
    for damage in ["gone", "damaged", "cut", "a refused list"] {
        for is_changed in [false, true] {
            let row = format!("{damage}, list changed: {is_changed}");
            let (w, one, two) = pair("t49");
            let command = if is_changed { "node" } else { "npx" };
            let text = w.text().replace("\"npx\"", &format!("\"{command}\""));
            w.put(&text);
            let record = w.record().to_string();
            let broken = match damage {
                "damaged" => "not JSON".to_owned(),
                "cut" => record[..record.len() / 2].to_owned(),
                _ => record.replace("v = 1", "v = 2"),
            };
            std::fs::write(w.record_path(), &broken).expect("the record");
            if damage == "gone" {
                std::fs::remove_file(w.record_path()).expect("the record");
            }
            let entries = w.ks.entries();
            let w = w.restart();
            assert_eq!(w.given(&one), "offOrGone", "{row}");
            assert_eq!(w.given(&two), "offOrGone", "{row}");
            assert_eq!(w.book.servers(&pa()), Vec::<(String, String)>::new());
            let status = w.status();
            assert_eq!(status.state, HELD, "{row}");
            assert!(!status.can_put_back, "{row}");
            let changes = status.changes.expect("the changes");
            let want = [(Kind::Added, one.clone()), (Kind::Added, two.clone())];
            assert_eq!(kinds(&changes), want, "{row}");
            assert_eq!(w.text(), text, "{row}");
            assert_eq!(w.ks.entries(), entries, "{row}");
            assert_eq!(why(w.book.accept_change(&w.hash())), "ok", "{row}");
            assert_eq!(w.given(&one), bearer(SITE, KEY), "{row}");
            assert_eq!(w.given(&two), format!("{command} | TOKEN={KEY2}"), "{row}");
            let token = env::shown(&w.view(&two)).remove(0).1;
            assert!(token.state.is_some(), "{row}");
        }
    }
}
