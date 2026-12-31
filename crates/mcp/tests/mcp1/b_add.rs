//! Adding, showing and switching servers, restarts and two windows: T-MCP1-01, 08, 09, 16, 19 and 27.

use svapna_protocol::{NewToolServer, ToolServerKeyState, ToolServersState};

use crate::env;
use crate::h::*;

/// T-MCP1-01: the list has the name, the address and the key's id; the key is only in the key store.
#[test]
fn t01_adding_a_service() {
    let w = W::new("t01");
    w.told_nothing();
    let id = w.add(&service("GitHub", SITE, Some(KEY)));
    let told = w.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].state, ToolServersState::Ok);
    let shown = w.view(&id);
    assert!(shown.on);
    assert_eq!(
        (shown.name.as_str(), shown.project_id),
        ("GitHub", uid(0xa))
    );
    let key = key_id(&w.view(&id));
    let text = w.text();
    for line in [
        "name = \"GitHub\"".to_owned(),
        format!("address = \"{SITE}\""),
        format!("key = \"{key}\""),
    ] {
        assert!(text.contains(&line), "{line}: {text}");
    }
    assert_eq!(w.ks.holding(KEY).len(), 1);
    assert_eq!(w.given(&id), bearer(SITE, KEY));
    let ready = w.open(&id).expect("a usable server");
    assert!(!format!("{ready:?}{:?}", w.book).contains(KEY));
    assert_eq!(w.names_in(&pb()), Vec::<String>::new());
    w.told_nothing();
    w.swept(&[KEY]);
}

/// T-MCP1-08: a server is in its own project, and in every one while the tick is set.
#[test]
fn t08_one_project_or_all() {
    let w = W::new("t08");
    let pc = svapna_store::ProjectId::parse(&uid(0xc)).expect("id");
    let one = w.add(&service("One", SITE, Some(KEY)));
    let ticked = NewToolServer {
        all_projects: true,
        ..service("All", SITE, Some(KEY2))
    };
    let all = w.add(&ticked);
    assert_eq!(w.names_in(&pa()), ["One", "All"]);
    assert_eq!(w.names_in(&pb()), ["All"]);
    assert_eq!(w.names_in(&pc), ["All"]);
    assert_eq!(why(w.book.open(&pb(), &one)), "offOrGone");
    assert_eq!(why(w.book.open(&pc, &all)), "ok");
    let mut unticked = kept(&w.view(&all));
    unticked.all_projects = false;
    assert_eq!(why(w.edit(&all, &unticked)), "ok");
    assert_eq!(w.names_in(&pa()), ["One", "All"], "where it was added");
    assert_eq!(w.names_in(&pb()), Vec::<String>::new());
    assert_eq!(why(w.book.open(&pc, &all)), "offOrGone");
    assert_eq!(w.given(&all), bearer(SITE, KEY2));
}

/// T-MCP1-09: off keeps the key and every field, over a restart too.
#[test]
fn t09_off_keeps_everything() {
    let w = W::new("t09");
    let id = w.add(&service("GitHub", SITE, Some(KEY)));
    let before = w.view(&id);
    assert_eq!(w.book.servers(&pa()), [(id.clone(), "GitHub".to_owned())]);
    assert_eq!(why(w.book.set_on(&id, false)), "ok");
    let w = w.restart();
    let mut off = w.view(&id);
    assert!(!off.on);
    off.on = true;
    assert_eq!(off, before);
    assert_eq!(w.ks.holding(KEY).len(), 1);
    assert_eq!(w.given(&id), "offOrGone");
    assert_eq!(w.book.servers(&pa()), Vec::<(String, String)>::new());
    assert_eq!(why(w.book.set_on(&id, true)), "ok");
    assert_eq!(w.given(&id), bearer(SITE, KEY));
}

/// T-MCP1-16: no server gets the key of one that is gone, in another project or of another home.
#[test]
fn t16_no_key_without_its_entry() {
    let w = W::new("t16");
    let gone = w.add(&service("GitHub", SITE, Some(KEY)));
    assert_eq!(why(w.book.remove(&gone)), "ok");
    let again = w.add(&service("GitHub", SITE, None));
    assert_eq!(w.given(&again), SITE, "no header at all");
    assert_eq!(service_values(&w.view(&again)).0, None);

    let mine = w.add(&service("Same", SITE, Some(KEY)));
    let theirs = w.add_in(&pb(), &service("Same", SITE, Some(KEY2)));
    assert_eq!(w.given(&mine), bearer(SITE, KEY));
    let other = w.book.open(&pb(), &theirs).expect("PB's own");
    assert_eq!(other.server_id, theirs);
    assert_eq!(why(w.open(&theirs)), "offOrGone");

    let second = W::on(Root::new("mcp1-t16-b"), w.ks.clone(), "ffffffffffff");
    let far = second.add(&service("Same", SITE, Some(KEY2)));
    second.put(&w.text());
    let hash = second.hash();
    assert_eq!(why(second.book.accept_change(&hash)), "ok");
    assert_eq!(second.given(&mine), "enterKeyAgain key", "another home's");
    assert_eq!(second.given(&far), "offOrGone");
    assert_eq!(w.given(&mine), bearer(SITE, KEY));
}

/// T-MCP1-19: a restart and an edit keep every other byte: order, comments and fields of a newer version.
#[test]
fn t19_survives_a_restart() {
    let w = W::new("t19");
    let first = w.add(&service("First", SITE, Some(KEY)));
    let ticked = NewToolServer {
        all_projects: true,
        ..program("Größe 工具", "npx", vec![plain("-y")], &[("TOKEN", KEY2)])
    };
    let second = w.add(&ticked);
    let third = w.add(&service("Third", SITE, None));
    assert_eq!(why(w.book.set_on(&third, false)), "ok");
    let text = w.text().replacen("v = 1\n", &format!("v = 1\n{NOTE}"), 1);
    let text = changed(
        &text,
        &second,
        "kind = \"program\"",
        "kind = \"program\" # mine\nretries = 3",
    );
    w.put(&text);
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    let before: Vec<_> = [&first, &second, &third].map(|id| w.view(id)).into();
    let w = w.restart();
    assert_eq!(w.state(), ToolServersState::Ok);
    assert_eq!(w.book.list(&pa()).servers, before);
    assert_eq!(w.text(), text);
    assert_eq!(why(w.rename(&first, "Renamed")), "ok");
    assert_eq!(
        w.text(),
        text.replace("name = \"First\"", "name = \"Renamed\"")
    );
    assert_eq!(w.names_in(&pa()), ["Renamed", "Größe 工具", "Third"]);
    assert_eq!(w.given(&second), format!("npx | -y | TOKEN={KEY2}"));
    assert_eq!(why(w.book.set_on(&second, false)), "ok");
    assert_eq!(why(w.book.set_on(&second, true)), "ok");
    assert!(w.text().contains("# mine\nretries = 3"), "{}", w.text());
    let (_, value) = env::shown(&w.view(&second)).remove(0);
    assert_eq!(value.state, Some(ToolServerKeyState::Saved));
}

/// T-MCP1-27: a save over a newer entry is out of date, and two adds at once are both there.
#[test]
fn t27_two_windows() {
    let w = W::new("t27");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let seen = w.view(&id);
    let mut moved = kept(&seen);
    moved.setup = service_with("S1", HERE, "Authorization", Some(value(KEY2))).setup;
    let renamed = NewToolServer {
        name: "Mine".to_owned(),
        ..kept(&seen)
    };
    assert_eq!(why(w.book.edit(&id, &seen.hash, &moved)), "ok");
    assert_eq!(why(w.book.edit(&id, &seen.hash, &renamed)), "outOfDate");
    let now = w.view(&id);
    assert_eq!(
        (now.name.as_str(), address_of(&now)),
        ("S1", HERE.to_owned())
    );

    assert_eq!(why(w.book.set_on(&id, false)), "ok");
    assert_eq!(w.view(&id).hash, now.hash, "the switch isn't in the hash");
    std::thread::scope(|s| {
        for name in ["S3", "S4"] {
            let book = &w.book;
            s.spawn(move || {
                book.add(&pa(), &service(name, SITE, None)).expect("add");
            });
        }
    });
    let mut names = w.names_in(&pa());
    names.sort();
    assert_eq!(names, ["S1", "S3", "S4"]);
}
