//! Where a kept value may go: T-MCP1-24, 25, 39, 40 and 41.

use svapna_protocol::{
    NewToolServerArg, NewToolServerSetup, Secret, ToolServerArg, ToolServerKeyState,
    ToolServerSetup, ToolServersState,
};

use crate::env;
use crate::h::*;

/// T-MCP1-24: a key isn't given out for another address, also when list and record were changed while svapna was closed.
#[test]
fn t24_a_key_never_follows_the_address() {
    for (address, is_same) in [
        ("https://other.example.test/mcp", false),
        ("https://localhost:4001/mcp", false),
        ("http://localhost:4000/mcp", false),
        ("https://localhost:4000/other", true),
    ] {
        let w = W::new("t24");
        let id = w.add(&service("S1", HERE, Some(KEY)));
        w.put_accepted(&changed(&w.text(), &id, HERE, address));
        let w = w.restart();
        assert_eq!(w.state(), ToolServersState::Ok);
        if is_same {
            assert_eq!(w.given(&id), bearer(address, KEY));
            continue;
        }
        assert_eq!(w.given(&id), "enterKeyAgain key", "{address}");
        let key = service_values(&w.view(&id)).0.expect("a key");
        assert_eq!(key.state, Some(ToolServerKeyState::EnterAgain));
        w.swept(&[KEY]);
        assert_eq!(why(w.edit(&id, &service("S1", address, Some(KEY)))), "ok");
        assert_eq!(w.given(&id), bearer(address, KEY));
    }
}

/// T-MCP1-25: a list changed while svapna was closed is held; with the record changed to match, the new command counts, the accepted risk.
#[test]
fn t25_a_changed_list_after_a_restart() {
    let w = W::new("t25");
    let id = w.add(&program("S2", "npx", Vec::new(), &[("TOKEN", KEY)]));
    let other = w.add(&service("S1", SITE, Some(KEY2)));
    let text = changed(&w.text(), &id, "\"npx\"", "\"node\"");
    w.put(&text);
    let w = w.restart();
    assert_eq!(w.told().len(), 1, "told at the start");
    assert_eq!(w.state(), ToolServersState::ChangedOutside);
    assert_eq!(w.given(&id), format!("npx | TOKEN={KEY}"));
    w.put_accepted(&text);
    let w = w.restart();
    assert_eq!(w.state(), ToolServersState::Ok);
    assert_eq!(w.given(&id), format!("node | TOKEN={KEY}"));
    assert_eq!(w.given(&other), bearer(SITE, KEY2));
}

/// T-MCP1-39: "keep" only for a value of the same server in the same place.
#[test]
fn t39_a_kept_value_stays_in_its_place() {
    let w = W::new("t39");
    let one = w.add(&service("S1", &format!("{SITE}?t={KEY}"), Some(KEY)));
    let three = w.add(&service("S3", SITE, Some(KEY2)));
    let args = vec![plain("--token"), hidden(KEY), plain("last")];
    let two = w.add(&program("S2", "npx", args, &[("TOKEN", KEY2)]));
    let (key, rest) = service_values(&w.view(&one));
    let (key, rest) = (key.expect("a key").value_id, rest.expect("a rest").value_id);
    let argument = match &w.view(&two).setup {
        ToolServerSetup::Program { args, .. } => match &args[1] {
            ToolServerArg::Kept(kept) => kept.value_id.clone(),
            other @ ToolServerArg::Text(_) => panic!("{other:?}"),
        },
        other @ ToolServerSetup::Service { .. } => panic!("{other:?}"),
    };
    let token = env::shown(&w.view(&two)).remove(0).1.value_id;
    let before = w.disk();

    let with_key = |id: &str| service_with("S1", SITE, "Authorization", Some(keep(id)));
    for id in [&rest, &key_id(&w.view(&three)), &uid(9)] {
        assert_eq!(why(w.edit(&one, &with_key(id))), "enterKeyAgain key");
    }
    let mut with_rest = service("S1", SITE, None);
    hide(&mut with_rest, false, Some(&key));
    assert_eq!(why(w.edit(&one, &with_rest)), "enterKeyAgain address");
    let copied = service_with("New", SITE, "Authorization", Some(keep(&key)));
    let added = w.book.add(&pa(), &copied);
    assert_eq!(why(added), "enterKeyAgain key", "a new server");

    let kept_argument = |id: &str| NewToolServerArg::Secret(keep(id));
    for (args, env, want) in [
        (
            Vec::new(),
            vec![env::kept("OTHER", &token)],
            "enterKeyAgain env.OTHER",
        ),
        (
            Vec::new(),
            vec![env::kept("TOKEN", &argument)],
            "enterKeyAgain env.TOKEN",
        ),
        (
            vec![kept_argument(&token)],
            Vec::new(),
            "enterKeyAgain args.0",
        ),
        (
            vec![kept_argument(&key)],
            Vec::new(),
            "enterKeyAgain args.0",
        ),
    ] {
        let mut server = program("S2", "npx", args, &[]);
        if let NewToolServerSetup::Program { env: sent, .. } = &mut server.setup {
            *sent = env;
        }
        assert_eq!(why(w.edit(&two, &server)), want);
    }
    assert_eq!(w.disk(), before);

    let mut moved = kept(&w.view(&two));
    if let NewToolServerSetup::Program { args, .. } = &mut moved.setup {
        args.rotate_left(1);
    }
    assert_eq!(why(w.edit(&two, &moved)), "ok");
    let want = format!("npx | {KEY} | last | --token | TOKEN={KEY2}");
    assert_eq!(w.given(&two), want);
}

/// T-MCP1-40: editing list and record can't move a key to another kind, place or server.
#[test]
fn t40_edited_files_cant_move_a_key() {
    let mut w = W::new("t40");
    let one = w.add(&service("S1", &format!("{SITE}?t={KEY2}"), Some(KEY)));
    let two = w.add(&program("S2", "npx", Vec::new(), &[("TOKEN", KEY2)]));
    let three = w.add(&service("S3", SITE, Some(KEY2)));
    let (key, rest) = service_values(&w.view(&one));
    let (key, rest) = (key.expect("a key").value_id, rest.expect("a rest").value_id);
    let text = w.text();
    let entries = w.ks.entries();

    let evil = program_lines("evil");
    let as_value = format!("{evil}\n{}", env::line(&[("TOKEN", &key)]));
    let as_argument = format!("{evil}\nargs = [{{ secret = \"{key}\" }}]");
    let in_place = |lines: &str| {
        let others = without_entry(&text, &one);
        format!("{others}{}", entry_of(&one, "S1", &pa(), lines))
    };
    let beside = |lines: &str| format!("{text}{}", entry(9, "S9", &pa(), lines));
    let no_key = changed(&text, &one, &format!("key = \"{key}\"\n"), "");
    let no_rest = changed(&text, &one, &format!("addressRest = \"{rest}\"\n"), "");
    let with_key = format!("{}\nkey = \"{key}\"", service_lines(SITE));
    for (row, new, moved, want) in [
        ("a program's value", in_place(&as_value), &one, "env.TOKEN"),
        (
            "a program's argument",
            in_place(&as_argument),
            &one,
            "args.0",
        ),
        (
            "the key as the rest",
            changed(&no_key, &one, &rest, &key),
            &one,
            "address",
        ),
        (
            "the rest as the key",
            changed(&no_rest, &one, &key, &rest),
            &one,
            "key",
        ),
        (
            "another name",
            changed(&text, &two, "TOKEN", "OTHER"),
            &two,
            "env.OTHER",
        ),
        ("another service", beside(&with_key), &uid(9), "key"),
        ("another program", beside(&as_value), &uid(9), "env.TOKEN"),
    ] {
        w.put_accepted(&new);
        w = w.restart();
        assert_eq!(w.state(), ToolServersState::Ok, "{row}");
        assert_eq!(w.given(moved), format!("enterKeyAgain {want}"), "{row}");
        assert_eq!(w.given(&three), bearer(SITE, KEY2), "{row}");
        w.swept(&[KEY, KEY2]);
        assert_eq!(w.ks.entries(), entries, "{row}");
    }
    w.put_accepted(&text);
    let w = w.restart();
    assert_eq!(
        w.given(&one),
        format!("{SITE}?t={KEY2} | Authorization: Bearer {KEY}")
    );
}

/// T-MCP1-41: another scheme, host or port needs the key and the hidden rest entered again; another path doesn't.
#[test]
fn t41_another_address() {
    let mut w = W::new("t41");
    let query = format!("?token={KEY2}");
    let id = w.add(&service("S1", &format!("{HERE}{query}"), Some(KEY)));
    let start = (w.text(), w.record().to_string(), w.ks.image());
    let far = "https://other.example.test/mcp";
    let hidden_path = format!("{far}/s/{KEY2}");
    let both = |w: &W, address: &str| {
        let mut server = kept(&w.view(&id));
        if let NewToolServerSetup::Service { address: sent, .. } = &mut server.setup {
            *sent = Secret::new(address.to_owned());
        }
        server
    };
    let anew = |address: &str, tick: bool, key: Option<&str>| {
        let mut server = service("S1", address, key);
        hide(&mut server, tick, None);
        server
    };
    let rest = service_values(&w.view(&id)).1.expect("a rest").value_id;
    let kept_rest = |address: &str, tick: bool| {
        let mut server = service("S1", address, Some(KEY));
        hide(&mut server, tick, Some(&rest));
        server
    };
    let old = bearer(&format!("{HERE}{query}"), KEY);

    for (server, want) in [
        (both(&w, far), "enterKeyAgain key"),
        (both(&w, "https://localhost:4001/mcp"), "enterKeyAgain key"),
        (both(&w, "http://localhost:4000/mcp"), "enterKeyAgain key"),
        (kept_rest(far, false), "enterKeyAgain address"),
        (kept_rest(HERE, true), "enterKeyAgain address"),
        (
            both(&w, "https://localhost:4000/mcp?a=b"),
            "address QueryWithKeep",
        ),
    ] {
        let before = w.disk();
        assert_eq!(why(w.edit(&id, &server)), want);
        assert_eq!(w.disk(), before, "{want}");
        assert_eq!(w.given(&id), old);
    }
    let taken = [
        (
            anew(&format!("{far}?token=1"), false, Some("k")),
            format!("{far}?token=1 | Authorization: Bearer k"),
        ),
        (anew(far, false, None), far.to_owned()),
        (
            both(&w, "https://localhost:4000/other"),
            format!("https://localhost:4000/other{query} | Authorization: Bearer {KEY}"),
        ),
        (both(&w, "https://LOCALHOST:4000/mcp"), old.clone()),
        (
            anew(&hidden_path, true, Some(KEY)),
            bearer(&hidden_path, KEY),
        ),
    ];
    for (server, want) in taken {
        std::fs::write(w.list_path(), &start.0).expect("the list");
        std::fs::write(w.record_path(), &start.1).expect("the record");
        w = W::on(w.root, start.2.image(), HOME);
        assert_eq!(why(w.edit(&id, &server)), "ok", "{want}");
        assert_eq!(w.given(&id), want);
        for key in [KEY, KEY2] {
            let is_used = want.contains(key);
            assert_eq!(!w.ks.holding(key).is_empty(), is_used, "{want}");
        }
        w.swept(&[KEY, KEY2]);
    }
}

/// T-MCP1-41 (K6): a hidden path stays hidden when its tick is cleared, unless the address is entered again.
#[test]
fn t41_the_tick() {
    let w = W::new("t41b");
    let whole = format!("https://localhost:4000/s/{KEY2}/mcp");
    let mut ticked = service("S1", &whole, Some(KEY));
    hide(&mut ticked, true, None);
    let id = w.add(&ticked);
    let rest = service_values(&w.view(&id)).1.expect("a rest").value_id;
    let before = w.disk();
    let mut cleared = kept(&w.view(&id));
    hide(&mut cleared, false, Some(&rest));
    assert_eq!(why(w.edit(&id, &cleared)), "enterKeyAgain address");
    let mut other_path = service("S1", "https://localhost:4000/x", Some(KEY));
    hide(&mut other_path, true, Some(&rest));
    assert_eq!(why(w.edit(&id, &other_path)), "address QueryWithKeep");
    assert_eq!(w.disk(), before);
    assert_eq!(w.given(&id), bearer(&whole, KEY));
    w.swept(&[KEY, KEY2]);

    let key = key_id(&w.view(&id));
    let plain = "https://localhost:4000/open/mcp";
    let entered = service_with("S1", plain, "Authorization", Some(keep(&key)));
    assert_eq!(why(w.edit(&id, &entered)), "ok");
    assert_eq!(address_of(&w.view(&id)), plain);
    assert_eq!(w.given(&id), bearer(plain, KEY));
    assert_eq!(w.ks.holding(KEY2), Vec::<String>::new());
}
