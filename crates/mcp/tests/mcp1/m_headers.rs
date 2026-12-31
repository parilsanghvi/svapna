//! Further headers of a service: T-MCP1-56 to 60 and 62.

use svapna_protocol::{
    NewToolServer, NewToolServerEnv, NewToolServerSetup, Secret, ToolServerArg, ToolServerKeyState,
    ToolServerSecret, ToolServerSetup, ToolServerView, ToolServersFault as Fault, ToolServersState,
};

use crate::c_entry::RESERVED;
use crate::env;
use crate::h::*;

const TEAM: &str = "MARK-1-QaWsEdRfTg";
const MARK2: &str = "MARK-2-ZxCvBnMkLp";

const HELD: ToolServersState = ToolServersState::ChangedOutside;

type Enter = fn(&str, &str) -> NewToolServerEnv;

const TICKS: [(&str, Enter); 2] = [("ticked", env::entered), ("in plain", env::in_plain)];

/// S1 at `address` with KEY, X-Team in plain and X-Project-Token ticked with KEY2: the home, its id and the id of the ticked value.
fn one(label: &str, address: &str) -> (W, String, String) {
    let w = W::new(label);
    let sent = vec![
        env::in_plain("X-Team", TEAM),
        env::entered("X-Project-Token", KEY2),
    ];
    let id = w.add(&with_headers(service("S1", address, Some(KEY)), sent));
    let token = kept_id(&w.view(&id));
    (w, id, token)
}

fn given(address: &str) -> String {
    format!(
        "{} | X-Team: {TEAM} | X-Project-Token: {KEY2}",
        bearer(address, KEY)
    )
}

fn headers_of(view: &ToolServerView) -> Vec<(&str, &ToolServerArg)> {
    match &view.setup {
        ToolServerSetup::Service { headers, .. } => headers
            .iter()
            .map(|sent| (sent.name.as_str(), &sent.value))
            .collect(),
        ToolServerSetup::Program { .. } => panic!("{} is a program", view.name),
    }
}

/// Each header as a window sees it: `name: text`, or `name = id` for a ticked one.
fn shown(view: &ToolServerView) -> Vec<String> {
    let headers = headers_of(view).into_iter();
    headers
        .map(|(name, value)| match value {
            ToolServerArg::Text(text) => format!("{name}: {text}"),
            ToolServerArg::Kept(kept) => format!("{name} = {}", kept.value_id),
        })
        .collect()
}

fn kept_id(view: &ToolServerView) -> String {
    let headers = headers_of(view).into_iter();
    let mut ids = headers.filter_map(|(_, value)| match value {
        ToolServerArg::Kept(kept) => Some(kept.value_id.clone()),
        ToolServerArg::Text(_) => None,
    });
    ids.next().expect("a ticked header")
}

/// The server as it is now, with other headers.
fn now_with(w: &W, id: &str, sent: Vec<NewToolServerEnv>) -> NewToolServer {
    with_headers(kept(&w.view(id)), sent)
}

/// The same at another address, with a key.
fn moved(mut server: NewToolServer, to: &str, new_key: ToolServerSecret) -> NewToolServer {
    if let NewToolServerSetup::Service { address, key, .. } = &mut server.setup {
        *address = Secret::new(to.to_owned());
        *key = Some(new_key);
    }
    server
}

/// T-MCP1-56: a plain and a ticked header are given out beside the key; the list and a window have the text of the one and the id of the other.
#[test]
fn t56_beside_the_key() {
    let (w, id, token) = one("t56a", SITE);
    let w = w.restart();
    assert_eq!(w.given(&id), given(SITE));
    let view = w.view(&id);
    let want = [
        format!("X-Team: {TEAM}"),
        format!("X-Project-Token = {token}"),
    ];
    assert_eq!(shown(&view), want);
    let states: Vec<_> = headers_of(&view)
        .into_iter()
        .filter_map(|(_, value)| match value {
            ToolServerArg::Kept(kept) => Some(kept.state),
            ToolServerArg::Text(_) => None,
        })
        .collect();
    assert_eq!(
        states,
        [Some(ToolServerKeyState::Saved)],
        "one ticked header"
    );
    let line = format!("headers = {{ X-Team = {TEAM}, X-Project-Token = {{ secret = {token} }} }}");
    let record = w.record();
    let accepted = record["accepted"].as_str().expect("the accepted list");
    for (place, text) in [("the list", w.text().as_str()), ("the record", accepted)] {
        assert!(text.replace('"', "").contains(&line), "{place}: {text}");
    }
    assert_eq!(w.ks.names().len(), 4, "two values with their part 0");
    assert_eq!(w.ks.holding(TEAM), Vec::<String>::new());
    w.swept(&[KEY, KEY2]);
}

/// T-MCP1-56: a value is given out as entered but for the spaces around it, with and without the tick, a key or not.
#[test]
fn t56_as_entered() {
    let w = W::new("t56b");
    let mut all = Vec::new();
    for (typed, sent) in [
        ("Bearer abc-def", "Bearer abc-def"),
        ("one-word", "one-word"),
        ("  a b  ", "a b"),
        ("a \"b\", 'c'; \\d # e", "a \"b\", 'c'; \\d # e"),
        ("{ secret = \"x\" }", "{ secret = \"x\" }"),
    ] {
        for (key, start) in [(None, SITE.to_owned()), (Some(KEY), bearer(SITE, KEY))] {
            let headers = vec![env::in_plain("X-One", typed), env::entered("X-Two", typed)];
            let name = format!("S{}", all.len());
            let id = w.add(&with_headers(service(&name, SITE, key), headers));
            all.push((id, format!("{start} | X-One: {sent} | X-Two: {sent}")));
        }
    }
    for (id, want) in &all {
        assert_eq!(w.given(id), *want);
    }
    let w = w.restart();
    for (id, want) in &all {
        assert_eq!(w.given(id), *want, "after a restart");
    }
}

/// T-MCP1-57: a further header's name has the rules of the key's header, and is there once, whatever its letter case.
#[test]
fn t57_names() {
    let w = W::new("t57a");
    let before = w.disk();
    let (longest, longer) = ("x".repeat(256), "x".repeat(257));
    for (tick, enter) in TICKS {
        let refused = |server: NewToolServer, names: &[&str]| {
            let sent = names.iter().map(|name| enter(name, "a")).collect();
            why(w.book.add(&pa(), &with_headers(server, sent)))
        };
        let open = || service("No", SITE, None);
        for name in RESERVED {
            for name in [name.to_owned(), name.to_lowercase(), name.to_uppercase()] {
                let said = refused(open(), &[name.as_str()]);
                assert_eq!(said, "headers ReservedHeader", "{tick}: {name}");
            }
        }
        for (name, want) in [
            ("", "headers Empty"),
            ("X Key", "headers BadCharacter"),
            ("X:Key", "headers BadCharacter"),
            ("X-Key\r\nHost", "headers BadCharacter"),
            ("\u{41A}\u{43B}\u{44E}\u{447}", "headers BadCharacter"),
            (longer.as_str(), "headers TooLong"),
        ] {
            assert_eq!(refused(open(), &[name]), want, "{tick}: {name:?}");
        }
        let twice = refused(open(), &["X-Team", "X-Other", "x-team"]);
        assert_eq!(twice, "headers.x-team Twice", "{tick}");
        for key in [None, Some(KEY)] {
            let said = refused(service("No", SITE, key), &["authorization"]);
            assert_eq!(said, "headers.authorization Twice", "{tick}: {key:?}");
            let own = service_with("No", SITE, "X-Api-Key", key.map(value));
            let said = refused(own, &["X-API-KEY"]);
            assert_eq!(said, "headers.X-API-KEY Twice", "{tick}: {key:?}");
        }
    }
    assert_eq!(w.disk(), before);
    let sent = vec![env::in_plain(&longest, "a")];
    let id = w.add(&with_headers(service("S1", SITE, None), sent));
    assert_eq!(w.given(&id), format!("{SITE} | {longest}: a"));
}

/// T-MCP1-57: a value has the same limits with and without the tick, and no refusal repeats it.
#[test]
fn t57_values() {
    let w = W::new("t57b");
    let longest = long_key(16_384, 57);
    for (tick, enter) in TICKS {
        let with = |text: &str| with_headers(service("S", SITE, None), vec![enter("X-Team", text)]);
        let id = w.add(&with(&longest));
        let is_same = w.given(&id) == format!("{SITE} | X-Team: {longest}");
        assert!(is_same, "{tick}: the longest value");
        assert_eq!(why(w.book.remove(&id)), "ok");

        let before = w.disk();
        for (text, want) in [
            (String::new(), "headers.X-Team Empty"),
            ("   ".to_owned(), "headers.X-Team Empty"),
            (
                format!("{TEAM}\r\nX-Other: 1"),
                "headers.X-Team BadCharacter",
            ),
            (format!("{TEAM}\tb"), "headers.X-Team BadCharacter"),
            (format!("{TEAM}\u{E9}"), "headers.X-Team BadCharacter"),
            (format!("{longest}x"), "headers.X-Team TooLong"),
        ] {
            let e = w.book.add(&pa(), &with(&text)).expect_err("a bad value");
            assert_eq!(said(&e), want, "{tick}");
            let told = format!("{e} {e:?}");
            let start: String = text.trim().chars().take(12).collect();
            let has_it = !start.is_empty() && told.contains(&start);
            assert!(!has_it, "{tick}: {want} has the value");
        }
        assert_eq!(w.disk(), before, "{tick}");
    }
}

/// T-MCP1-57: 100 headers, and 65,536 characters of all that is kept, the key counted in and a plain header not.
#[test]
fn t57_together() {
    let w = W::new("t57c");
    let with = |key: Option<&str>, sent: Vec<NewToolServerEnv>| {
        with_headers(service("S", SITE, key), sent)
    };
    for (tick, enter) in TICKS {
        let mut sent: Vec<_> = (0..100).map(|n| enter(&format!("X-{n}"), "a")).collect();
        let id = w.add(&with(Some(KEY), sent.clone()));
        assert_eq!(why(w.open(&id)), "ok", "{tick}");
        assert_eq!(why(w.book.remove(&id)), "ok", "{tick}");
        sent.push(enter("X-100", "a"));
        let more = w.book.add(&pa(), &with(Some(KEY), sent));
        assert_eq!(why(more), "headers TooMany", "{tick}");
    }
    let key = long_key(16_384, 1);
    let mut sent: Vec<_> = (2..=4)
        .map(|n| env::entered(&format!("X-{n}"), &long_key(16_384, n)))
        .collect();
    sent.push(env::in_plain("X-Plain", &long_key(16_384, 5)));
    let id = w.add(&with(Some(&key), sent.clone()));
    assert_eq!(why(w.open(&id)), "ok");
    assert_eq!(why(w.book.remove(&id)), "ok");
    let before = w.disk();
    sent.push(env::entered("X-More", "a"));
    let over = w.book.add(&pa(), &with(Some(&key), sent));
    assert_eq!(why(over), "values TooLong");
    assert_eq!(w.disk(), before);
}

/// T-MCP1-58: kept headers stay through a new name, another path and another letter case of the header.
#[test]
fn t58_all_kept() {
    let (w, id, token) = one("t58a", SITE);
    let entries = w.ks.entries();
    assert_eq!(why(w.rename(&id, "Renamed")), "ok");
    assert_eq!(w.given(&id), given(SITE));

    let view = w.view(&id);
    let path = "https://tools.example.test/other";
    let elsewhere = moved(kept(&view), path, keep(&key_id(&view)));
    assert_eq!(why(w.edit(&id, &elsewhere)), "ok");
    assert_eq!(w.given(&id), given(path));

    let sent = vec![
        env::in_plain("X-Team", TEAM),
        env::kept("x-project-token", &token),
    ];
    assert_eq!(why(w.edit(&id, &now_with(&w, &id, sent))), "ok");
    let want = given(path).replace("X-Project-Token", "x-project-token");
    assert_eq!(w.given(&id), want, "the same header in small letters");
    assert_eq!(w.ks.entries(), entries, "nothing entered, nothing deleted");
}

/// T-MCP1-58: at another host, port or scheme a ticked header has to be entered again, and a plain one stays.
#[test]
fn t58_another_host() {
    for to in [
        SITE,
        "https://localhost:4001/mcp",
        "http://localhost:4000/mcp",
    ] {
        let (w, id, token) = one("t58b", HERE);
        let before = w.disk();
        let only_the_key = moved(kept(&w.view(&id)), to, value(KEY2));
        let refused = why(w.edit(&id, &only_the_key));
        assert_eq!(refused, "enterKeyAgain headers.X-Project-Token", "{to}");
        assert_eq!(w.disk(), before, "{to}");
        assert_eq!(w.given(&id), given(HERE), "{to}");

        let anew = vec![
            env::in_plain("X-Team", TEAM),
            env::entered("X-Project-Token", KEY),
        ];
        let all = moved(now_with(&w, &id, anew), to, value(KEY2));
        assert_eq!(why(w.edit(&id, &all)), "ok", "{to}");
        let want = format!(
            "{} | X-Team: {TEAM} | X-Project-Token: {KEY}",
            bearer(to, KEY2)
        );
        assert_eq!(w.given(&id), want);
        let names = w.ks.names();
        assert_eq!(names.len(), 4, "{to}: only the new values");
        assert!(!names.iter().any(|name| name.contains(&token)), "{to}");
    }
}

/// T-MCP1-58: a kept value is only given to the header it was entered for.
#[test]
fn t58_kept_for_another_place() {
    let (w, id, token) = one("t58c", SITE);
    let view = w.view(&id);
    let key = key_id(&view);
    let before = w.disk();
    let team = || env::in_plain("X-Team", TEAM);
    for (row, headers, want) in [
        (
            "renamed",
            vec![team(), env::kept("X-Other", &token)],
            "enterKeyAgain headers.X-Other",
        ),
        (
            "the key's id",
            vec![team(), env::kept("X-Project-Token", &key)],
            "enterKeyAgain headers.X-Project-Token",
        ),
        (
            "nobody's id",
            vec![team(), env::kept("X-Project-Token", &uid(9))],
            "enterKeyAgain headers.X-Project-Token",
        ),
        (
            "a plain one ticked",
            vec![env::kept("X-Team", &token)],
            "enterKeyAgain headers.X-Team",
        ),
    ] {
        let refused = why(w.edit(&id, &now_with(&w, &id, headers)));
        assert_eq!(refused, want, "{row}");
    }
    let as_key = moved(kept(&view), SITE, keep(&token));
    assert_eq!(why(w.edit(&id, &as_key)), "enterKeyAgain key");
    assert_eq!(w.disk(), before);
    assert_eq!(w.given(&id), given(SITE));
}

/// T-MCP1-58: the tick taken off and put on moves the value between the key store and the list, and leaves nothing behind.
#[test]
fn t58_the_tick() {
    let (w, id, token) = one("t58d", SITE);
    let sent = vec![
        env::entered("X-Team", MARK2),
        env::kept("X-Project-Token", &token),
    ];
    assert_eq!(why(w.edit(&id, &now_with(&w, &id, sent))), "ok");
    assert_eq!(w.given(&id), given(SITE).replace(TEAM, MARK2));
    w.swept(&[TEAM, MARK2, KEY, KEY2]);
    let w = w.restart();
    w.swept(&[TEAM, MARK2, KEY, KEY2]);

    let (w, id, _) = one("t58e", SITE);
    let sent = vec![
        env::in_plain("X-Team", TEAM),
        env::in_plain("X-Project-Token", MARK2),
    ];
    assert_eq!(why(w.edit(&id, &now_with(&w, &id, sent))), "ok");
    assert_eq!(w.given(&id), given(SITE).replace(KEY2, MARK2));
    assert_eq!(w.ks.holding(KEY2), Vec::<String>::new());
    assert_eq!(w.ks.names().len(), 2, "KEY and its part 0");
    w.swept(&[KEY, KEY2]);
}

/// T-MCP1-58, 62: without its last header a server is the one it was before the first, in the list too.
#[test]
fn t58_the_last_one_removed() {
    let w = W::new("t58f");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let (text, hash) = (w.text(), w.view(&id).hash);
    let sent = vec![
        env::in_plain("X-Team", TEAM),
        env::entered("X-Project-Token", KEY2),
    ];
    assert_eq!(why(w.edit(&id, &now_with(&w, &id, sent))), "ok");
    assert_eq!(w.given(&id), given(SITE));
    assert_eq!(why(w.edit(&id, &now_with(&w, &id, Vec::new()))), "ok");
    assert_eq!(w.given(&id), bearer(SITE, KEY));
    assert_eq!(w.text(), text, "no headers line");
    assert_eq!(w.view(&id).hash, hash);
    assert_eq!(w.ks.names().len(), 2, "KEY and its part 0");
}

/// S1 with KEY, and the list with a second service written by hand with these `headers`.
fn by_hand(w: &W, text: &str, headers: &str) {
    let lines = format!("{}\nheaders = {headers}", service_lines(SITE));
    w.put(&format!("{text}{}", entry(9, "S9", &pa(), &lines)));
}

/// T-MCP1-59: one bad header written by hand makes the whole list unreadable.
#[test]
fn t59_a_bad_one_by_hand() {
    let w = W::new("t59a");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let text = w.text();
    let team = |value: &str| format!("{{ X-Team = {value} }}");
    let many: Vec<String> = (0..101).map(|n| format!("X-{n} = \"a\"")).collect();
    let mut wrong = Vec::new();
    for (row, headers) in [
        ("a reserved name", "{ cookie = \"a\" }".to_owned()),
        ("a name with a space", "{ \"X Key\" = \"a\" }".to_owned()),
        ("spaces around a name", "{ \" X-Key \" = \"a\" }".to_owned()),
        (
            "a name twice",
            "{ X-Team = \"a\", x-team = \"b\" }".to_owned(),
        ),
        ("the key's header", "{ authorization = \"a\" }".to_owned()),
        ("empty", team("\"\"")),
        ("only spaces", team("\"   \"")),
        ("a line break inside", team("\"a\\nb\"")),
        ("a line break at the end", team("\"a\\n\"")),
        ("not ASCII", team("\"\u{E9}\"")),
        ("too long", team(&format!("\"{}\"", long_key(16_385, 59)))),
        ("a number", team("5")),
        ("a list", team("[\"a\"]")),
        ("no secret", team("{ text = \"a\" }")),
        ("a secret that is no id", team("{ secret = \"a\" }")),
        ("a secret that is a number", team("{ secret = 5 }")),
        ("a text", "\"X-Team: a\"".to_owned()),
        ("a list of all", "[\"X-Team\"]".to_owned()),
        ("101 of them", format!("{{ {} }}", many.join(", "))),
    ] {
        by_hand(&w, &text, &headers);
        let before = w.disk();
        let status = w.status();
        let is_bad =
            (status.state, status.fault) == (ToolServersState::Unreadable, Some(Fault::BadEntry));
        if !is_bad || w.given(&id) != "unreadable" || w.disk() != before {
            wrong.push(format!("{row}: {:?} {:?}", status.state, status.fault));
        }
    }
    assert!(wrong.is_empty(), "taken: {wrong:#?}");
    w.put(&text);
    assert_eq!(w.given(&id), bearer(SITE, KEY));
}

/// T-MCP1-59: right headers written by hand are held and work after accepting, as a table of their own too.
#[test]
fn t59_a_right_one_by_hand() {
    let w = W::new("t59b");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let text = w.text();
    let longest = long_key(16_384, 59);
    let hundred: Vec<String> = (0..100).map(|n| format!("X-{n} = \"a\"")).collect();
    let table = format!(
        "{}[server.headers]\nX-Team = \"a b\"\n",
        entry(9, "S9", &pa(), &service_lines(SITE))
    );
    let with = |lines: &str| entry(9, "S9", &pa(), lines);
    let line = |headers: &str| with(&format!("{}\nheaders = {headers}", service_lines(SITE)));
    let nobody = format!("{{ X-Team = {{ secret = \"{}\" }} }}", uid(5));
    let program = format!("{}\nheaders = {{ X-Team = \"a\" }}", program_lines("npx"));
    for (row, new, want) in [
        (
            "in line",
            line("{ X-Team = \"a b\" }"),
            format!("{SITE} | X-Team: a b"),
        ),
        ("a table", table, format!("{SITE} | X-Team: a b")),
        (
            "the longest",
            line(&format!("{{ X-Team = \"{longest}\" }}")),
            format!("{SITE} | X-Team: {longest}"),
        ),
        (
            "nobody's id",
            line(&nobody),
            "enterKeyAgain headers.X-Team".to_owned(),
        ),
        ("on a program", with(&program), "npx".to_owned()),
    ] {
        w.put(&format!("{text}{new}"));
        assert_eq!(w.state(), HELD, "{row}: {:?}", w.status().fault);
        assert_eq!(w.given(&id), bearer(SITE, KEY), "{row}");
        assert_eq!(w.given(&uid(9)), "offOrGone", "{row}");
        assert_eq!(why(w.book.accept_change(&w.hash())), "ok", "{row}");
        assert!(w.given(&uid(9)) == want, "{row}: given out otherwise");
        w.put(&text);
        assert_eq!(why(w.book.accept_change(&w.hash())), "ok", "{row}");
    }
    w.put(&format!(
        "{text}{}",
        line(&format!("{{ {} }}", hundred.join(", ")))
    ));
    assert_eq!(w.state(), HELD, "100 of them");
}

/// T-MCP1-59: headers in a table of their own are edited and removed in the app like those in one line.
#[test]
fn t59_a_table_in_the_app() {
    let w = W::new("t59c");
    let _ = w.add(&service("S1", SITE, Some(KEY)));
    let own = entry(9, "S9", &pa(), &service_lines(SITE));
    w.put(&format!(
        "{}{own}[server.headers]\nX-Team = \"a\"\n",
        w.text()
    ));
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    let id = uid(9);
    for (sent, want) in [
        (
            vec![env::in_plain("X-Team", "b"), env::entered("X-Key", KEY2)],
            format!("{SITE} | X-Team: b | X-Key: {KEY2}"),
        ),
        (Vec::new(), SITE.to_owned()),
    ] {
        assert_eq!(why(w.edit(&id, &now_with(&w, &id, sent))), "ok");
        assert_eq!(w.given(&id), want);
        assert_eq!(w.state(), ToolServersState::Ok);
    }
    assert!(!w.text().contains("headers"), "{}", w.text());
}

/// A change of the headers made in the list by hand, and what comes of it.
struct Outside {
    row: &'static str,
    from: String,
    to: String,
    /// The headers the change shows as new.
    after: Vec<String>,
    deletes_keys: bool,
    /// What the service gets once the change is accepted.
    accepted: String,
}

/// The rows for S1 with X-Region: eu beside its two headers; `token` is the id of the ticked one.
fn outside_changes(token: &str) -> Vec<Outside> {
    let team = format!("X-Team = \"{TEAM}\"");
    let region = "X-Region = \"eu\"";
    let ticked = format!("X-Project-Token = {{ secret = \"{token}\" }}");
    let lines = |team: &str, region: &str, rest: &str| -> Vec<String> {
        [
            format!("X-Team: {team}"),
            format!("X-Region: {region}"),
            rest.to_owned(),
        ]
        .into()
    };
    let own = format!("X-Project-Token = {token}");
    let sent = |team: &str, region: &str, token: &str| {
        let start = bearer(SITE, KEY);
        format!("{start} | X-Team: {team} | X-Region: {region} | X-Project-Token: {token}")
    };
    let row = |row, from: &str, to: String, after, accepted: String| Outside {
        row,
        from: from.to_owned(),
        to,
        after,
        deletes_keys: row == "the ticked one in plain",
        accepted,
    };
    vec![
        row(
            "another text",
            &team,
            format!("X-Team = \"{MARK2}\""),
            lines(MARK2, "eu", &own),
            sent(MARK2, "eu", KEY2),
        ),
        row(
            "the ticked one in plain",
            &ticked,
            format!("X-Project-Token = \"{MARK2}\""),
            lines(TEAM, "eu", &format!("X-Project-Token: {MARK2}")),
            sent(TEAM, "eu", MARK2),
        ),
        row(
            "a plain one with the other's id",
            &team,
            format!("X-Team = {{ secret = \"{token}\" }}"),
            vec![
                format!("X-Team = {token}"),
                "X-Region: eu".to_owned(),
                own.clone(),
            ],
            "enterKeyAgain headers.X-Team".to_owned(),
        ),
        row(
            "two values swapped",
            &format!("{team}, {region}"),
            format!("X-Team = \"eu\", X-Region = \"{TEAM}\""),
            lines("eu", TEAM, &own),
            sent("eu", TEAM, KEY2),
        ),
        row(
            "one gone",
            &format!("{region}, "),
            String::new(),
            vec![format!("X-Team: {TEAM}"), own.clone()],
            given(SITE),
        ),
        row(
            "one more",
            region,
            format!("{region}, X-New = \"{MARK2}\""),
            vec![
                format!("X-Team: {TEAM}"),
                "X-Region: eu".to_owned(),
                format!("X-New: {MARK2}"),
                own,
            ],
            sent(TEAM, &format!("eu | X-New: {MARK2}"), KEY2),
        ),
        row(
            "the ticked one renamed",
            &ticked,
            format!("X-Renamed = {{ secret = \"{token}\" }}"),
            lines(TEAM, "eu", &format!("X-Renamed = {token}")),
            "enterKeyAgain headers.X-Renamed".to_owned(),
        ),
    ]
}

/// T-MCP1-60: a header changed outside is held and shown with both values, a ticked one by its id only; the old ones are sent until it is accepted.
#[test]
fn t60_a_change_outside() {
    let rows = outside_changes("").len();
    for (n, accepts) in (0..rows).flat_map(|n| [(n, true), (n, false)]) {
        let (w, id, token) = one("t60", SITE);
        let three = vec![
            env::in_plain("X-Team", TEAM),
            env::in_plain("X-Region", "eu"),
            env::kept("X-Project-Token", &token),
        ];
        assert_eq!(why(w.edit(&id, &now_with(&w, &id, three))), "ok");
        let change = outside_changes(&token).remove(n);
        let row = format!("{}, accepted: {accepts}", change.row);
        let (old, text, entries) = (w.view(&id), w.text(), w.ks.entries());
        let (sent, approved) = (w.given(&id), w.fingerprint(&id));
        w.put(&changed(&text, &id, &change.from, &change.to));

        let status = w.status();
        assert_eq!(status.state, HELD, "{row}: {:?}", status.fault);
        let held = status.changes.expect("the changes");
        assert_eq!(held.len(), 1, "{row}");
        let before = held[0].before.as_ref().expect("the old entry");
        let after = held[0].after.as_ref().expect("the new entry");
        assert_eq!(shown(before), shown(&old), "{row}");
        assert_eq!(shown(after), change.after, "{row}");
        assert_ne!(before.hash, after.hash, "{row}");
        assert_eq!(held[0].deletes_keys, change.deletes_keys, "{row}");
        assert_eq!(w.ks.entries(), entries, "{row}: nothing deleted yet");
        assert_eq!(w.given(&id), sent, "{row}: still in use");
        assert_eq!(w.fingerprint(&id), approved, "{row}");
        w.swept(&[KEY, KEY2]);

        if accepts {
            assert_eq!(why(w.book.accept_change(&w.hash())), "ok", "{row}");
            assert_eq!(w.given(&id), change.accepted, "{row}");
            assert_ne!(
                w.book.fingerprint(&pa(), &id).unwrap_or_default().0,
                approved
            );
            let is_gone = w.ks.holding(KEY2).is_empty();
            assert_eq!(is_gone, change.deletes_keys, "{row}");
        } else {
            assert_eq!(why(w.book.put_back(&w.hash())), "ok", "{row}");
            assert_eq!(w.text(), text, "{row}");
            assert_eq!(w.given(&id), sent, "{row}");
            assert_eq!(w.fingerprint(&id), approved, "{row}");
        }
        w.swept(&[KEY, KEY2]);
    }
}

/// T-MCP1-62: every change of a header makes the server another one; the switch and the same headers sent again don't.
#[test]
fn t62_another_server() {
    let (w, id, token) = one("t62a", SITE);
    let own = |w: &W| (w.view(&id).hash, w.fingerprint(&id));
    let team = |text: &str| env::in_plain("X-Team", text);
    let ticked = || env::kept("X-Project-Token", &token);
    let mut seen = vec![own(&w)];
    for (row, sent) in [
        ("another text", vec![team(MARK2), ticked()]),
        (
            "one more",
            vec![team(MARK2), ticked(), env::in_plain("X-New", "a")],
        ),
        (
            "renamed",
            vec![team(MARK2), ticked(), env::in_plain("X-Newer", "a")],
        ),
        (
            "ticked",
            vec![team(MARK2), ticked(), env::entered("X-Newer", "a")],
        ),
        ("one gone", vec![team(MARK2), ticked()]),
        (
            "entered again",
            vec![team(MARK2), env::entered("X-Project-Token", KEY2)],
        ),
    ] {
        let last = own(&w);
        assert_eq!(why(w.edit(&id, &now_with(&w, &id, sent))), "ok", "{row}");
        let new = own(&w);
        assert_ne!(new.0, last.0, "{row}");
        assert!(seen.iter().all(|(_, old)| *old != new.1), "{row}");
        seen.push(new);
    }
    let last = own(&w);
    assert_eq!(why(w.edit(&id, &kept(&w.view(&id)))), "ok");
    assert_eq!(why(w.book.set_on(&id, false)), "ok");
    assert_eq!(why(w.book.set_on(&id, true)), "ok");
    let w = w.restart();
    assert_eq!(own(&w), last);
}

/// T-MCP1-62: an entry without further headers has the hash and the fingerprint it had before there were any, so an approval given then still counts.
#[test]
fn t62_an_old_entry_stays_the_same() {
    let w = W::new("t62b");
    let program = format!("{}\nenv = {{ LEVEL = \"a\" }}", program_lines("npx"));
    w.put(&format!(
        "v = 1\n{}{}",
        entry(8, "S8", &pa(), &service_lines(SITE)),
        entry(9, "S9", &pa(), &program)
    ));
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    // What was hashed on 30 December 2026, letter for letter.
    let old = |n: u32, setup: &str| {
        format!(
            r#"{{"id":"{}","name":"S{n}","project":"{}","all_projects":false,"created_at":"2026-12-29T10:00:00Z","setup":{setup}}}"#,
            uid(n),
            pa()
        )
    };
    let service = format!(
        r#"{{"Service":{{"address":"{SITE}","hides_path":false,"rest":null,"header":"Authorization","key":null}}}}"#
    );
    let program = r#"{"Program":{"command":"npx","args":[],"env":[["LEVEL",{"Text":"a"}]]}}"#;
    let record = w.record();
    for (n, setup) in [(8, service.as_str()), (9, program)] {
        let id = uid(n);
        let hash = sha256(&old(n, setup));
        assert_eq!(w.view(&id).hash, hash, "S{n}");
        let revision = record["revisions"][&id].as_str().expect("a revision");
        let approved = sha256(&format!("{revision}\n{hash}"));
        assert_eq!(w.fingerprint(&id), approved, "S{n}");
    }
}
