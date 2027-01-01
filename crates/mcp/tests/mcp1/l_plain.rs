//! Environment values with and without the "secret" tick: T-MCP1-17 and 51 to 54.

use svapna_protocol::{
    NewToolServer, NewToolServerEnv, NewToolServerSetup, ToolServerKeyState,
    ToolServersFault as Fault, ToolServersState,
};
use svapna_provider::KeyStoreError;

use crate::env;
use crate::h::*;

const MARK1: &str = "MARK-1-QaWsEdRfTg";
const MARK2: &str = "MARK-2-ZxCvBnMkLp";

const HELD: ToolServersState = ToolServersState::ChangedOutside;

fn with_values(values: Vec<NewToolServerEnv>) -> NewToolServer {
    let mut server = program("P", "npx", Vec::new(), &[]);
    if let NewToolServerSetup::Program { env, .. } = &mut server.setup {
        *env = values;
    }
    server
}

/// LEVEL in plain and TOKEN ticked.
fn both(level: &str, token: &str) -> NewToolServer {
    with_values(vec![
        env::in_plain("LEVEL", level),
        env::entered("TOKEN", token),
    ])
}

fn given(level: &str, token: &str) -> String {
    format!("npx | LEVEL={level} | TOKEN={token}")
}

/// A program with MARK-1 in plain and `token` ticked: the home, its id and the id of the ticked value.
fn one(label: &str, token: &str) -> (W, String, String) {
    let w = W::new(label);
    let id = w.add(&both(MARK1, token));
    let kept = env::shown(&w.view(&id)).remove(0).1.value_id;
    (w, id, kept)
}

/// T-MCP1-51: a value without the tick stands in plain in the list, the record and the window; a ticked one is there by its id only.
#[test]
fn t51_in_plain_or_kept() {
    let (w, id, kept) = one("t51a", KEY);
    let w = w.restart();
    let view = w.view(&id);
    assert_eq!(env::texts(&view), [("LEVEL", MARK1)]);
    let shown = env::shown(&view);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].0, "TOKEN");
    assert_eq!(shown[0].1.state, Some(ToolServerKeyState::Saved));
    let line = format!("env = {{ LEVEL = \"{MARK1}\", TOKEN = {{ secret = \"{kept}\" }} }}");
    let record = w.record();
    let accepted = record["accepted"].as_str().expect("the accepted list");
    for (place, text) in [("the list", w.text().as_str()), ("the record", accepted)] {
        assert!(text.contains(&line), "{place}: {text}");
    }
    let names = w.ks.names();
    assert_eq!(names.len(), 2, "KEY and its part 0: {names:?}");
    assert!(names.iter().all(|name| name.contains(&kept)), "{names:?}");
    assert_eq!(w.ks.holding(MARK1), Vec::<String>::new());
    assert_eq!(w.given(&id), given(MARK1, KEY));
    w.swept(&[KEY]);

    let mut looks_kept = kept_with(&w, &id, env::in_plain("LEVEL", &kept));
    looks_kept.name = "Looks kept".to_owned();
    assert_eq!(why(w.edit(&id, &looks_kept)), "ok");
    assert_eq!(w.given(&id), given(&kept, KEY), "an id as a text is a text");
}

/// The server as it is, with one value in place of the one with the same name.
fn kept_with(w: &W, id: &str, value: NewToolServerEnv) -> NewToolServer {
    let mut server = kept(&w.view(id));
    if let NewToolServerSetup::Program { env, .. } = &mut server.setup {
        let place = env.iter().position(|sent| sent.name == value.name);
        env[place.expect("a value of that name")] = value;
    }
    server
}

/// Every odd text comes back as it was entered, with and without the tick, also after the list was written and read again.
fn come_back_exactly(mut w: W) {
    let other = w.view(&w.book.servers(&pa())[0].0).server_id;
    let odd = [
        "",
        "  spaces around  ",
        "one\ntwo\tthree",
        "one\r\ntwo\r\n",
        "\n",
        "quo\"te 'tick' back\\slash # [[server]]",
        "'''\"\"\"",
        "\u{1F511} gr\u{F6}\u{DF}e",
        "${HOME}",
        "{ secret = \"x\" }",
    ];
    let mut wrong = Vec::new();
    let mut all = Vec::new();
    for (n, text) in odd.into_iter().enumerate() {
        // A ticked value can't be empty (C4).
        let ticked = if text.is_empty() { KEY } else { text };
        let server = NewToolServer {
            name: format!("P{n}"),
            ..both(text, ticked)
        };
        all.push((w.add(&server), given(text, ticked)));
    }
    for step in ["added", "another server renamed", "a restart"] {
        match step {
            "another server renamed" => assert_eq!(why(w.rename(&other, "Renamed")), "ok"),
            "a restart" => w = w.restart(),
            _ => {}
        }
        for (id, entered) in &all {
            let now = w.given(id);
            if now != *entered {
                wrong.push(format!("{step}: {entered:?} became {now:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-MCP1-51: both kinds of value are given out exactly as entered.
#[test]
fn t51_exactly_as_entered() {
    let w = W::new("t51b");
    let _ = w.add(&service("Other", SITE, None));
    come_back_exactly(w);
}

/// T-MCP1-51: the same in a list that an editor saved with Windows line ends.
#[test]
fn t51_exactly_with_windows_line_ends() {
    let w = W::new("t51c");
    let _ = w.add(&service("Other", SITE, None));
    w.put(&w.text().replace('\n', "\r\n"));
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    come_back_exactly(w);
}

/// T-MCP1-52: a kept value stays under its name in other letter case; with the tick off it is entered again, and nothing of the old one stays.
#[test]
fn t52_the_tick_taken_off() {
    let long = long_key(10_000, 52);
    let (w, id, kept) = one("t52a", &long);
    let cased = with_values(vec![
        env::in_plain("LEVEL", MARK1),
        env::kept("token", &kept),
    ]);
    assert_eq!(why(w.edit(&id, &cased)), "ok");
    assert_eq!(w.given(&id), format!("npx | LEVEL={MARK1} | token={long}"));

    for row in ["entered again", "its id sent as a text"] {
        let (w, id, own) = one("t52b", &long);
        let is_entered = row == "entered again";
        let text = if is_entered { KEY2 } else { own.as_str() };
        assert!(w.ks.names().len() > 2, "a value of many parts");
        let unticked = kept_with(&w, &id, env::in_plain("TOKEN", text));
        assert_eq!(why(w.edit(&id, &unticked)), "ok", "{row}");
        assert_eq!(w.given(&id), given(MARK1, text), "{row}");
        let view = w.view(&id);
        assert_eq!(env::texts(&view), [("LEVEL", MARK1), ("TOKEN", text)]);
        assert!(w.text().contains(text), "{row}");
        assert_eq!(w.ks.names(), Vec::<String>::new(), "{row}: a part is left");
        assert_eq!(w.status().keys_left, 0, "{row}");
        w.swept(&[&long]);
    }
}

/// T-MCP1-52: with the tick put on, the new value is only in the key store and the old text in no file.
#[test]
fn t52_the_tick_put_on() {
    let (w, id, _) = one("t52c", KEY);
    let ticked = kept_with(&w, &id, env::entered("LEVEL", KEY2));
    assert_eq!(why(w.edit(&id, &ticked)), "ok");
    assert_eq!(w.given(&id), given(KEY2, KEY));
    assert_eq!(env::texts(&w.view(&id)), Vec::<(&str, &str)>::new());
    assert_eq!(w.ks.holding(KEY2).len(), 1);
    w.swept(&[MARK1, KEY2, KEY]);
    let w = w.restart();
    assert_eq!(w.given(&id), given(KEY2, KEY));
    w.swept(&[MARK1, KEY2, KEY]);
}

/// T-MCP1-52: a tick put on without a value of its own, or with a store that fails, changes nothing.
#[test]
fn t52_a_tick_that_is_refused() {
    let (w, id, kept) = one("t52d", KEY);
    let before = w.disk();
    for other in [kept.as_str(), &uid(9)] {
        let ticked = kept_with(&w, &id, env::kept("LEVEL", other));
        assert_eq!(why(w.edit(&id, &ticked)), "enterKeyAgain env.LEVEL");
    }
    assert_eq!(w.disk(), before);
    w.ks.fail_at(Op::Write, 1, KeyStoreError::Failed);
    let ticked = kept_with(&w, &id, env::entered("LEVEL", KEY2));
    assert_eq!(why(w.edit(&id, &ticked)), "keyNotStored");
    let now = w.disk();
    assert!(now.0 == before.0 && now.2 == before.2, "list or keys moved");
    assert_eq!(w.given(&id), given(MARK1, KEY));
    w.swept(&[KEY, KEY2]);
}

/// A change made in the list by hand, and what comes of it.
struct Outside {
    row: &'static str,
    from: String,
    to: String,
    /// The plain values the change shows as new.
    texts: Vec<(&'static str, &'static str)>,
    /// The ids of the ticked values it shows as new.
    kept: Vec<String>,
    deletes_keys: bool,
    /// What the program gets once the change is accepted.
    accepted: String,
}

fn outside_changes(token: &str) -> Vec<Outside> {
    let level = format!("LEVEL = \"{MARK1}\"");
    let secret = |id: &str| format!("LEVEL = {{ secret = \"{id}\" }}");
    let own = vec![token.to_owned()];
    vec![
        Outside {
            row: "another text",
            from: level.clone(),
            to: format!("LEVEL = \"{MARK2}\""),
            texts: vec![("LEVEL", MARK2)],
            kept: own.clone(),
            deletes_keys: false,
            accepted: given(MARK2, KEY),
        },
        Outside {
            row: "ticked, now in plain",
            from: format!("TOKEN = {{ secret = \"{token}\" }}"),
            to: format!("TOKEN = \"{MARK2}\""),
            texts: vec![("LEVEL", MARK1), ("TOKEN", MARK2)],
            kept: Vec::new(),
            deletes_keys: true,
            accepted: given(MARK1, MARK2),
        },
        Outside {
            row: "in plain, now another's id",
            from: level.clone(),
            to: secret(token),
            texts: Vec::new(),
            kept: vec![token.to_owned(); 2],
            deletes_keys: false,
            accepted: "enterKeyAgain env.LEVEL".to_owned(),
        },
        Outside {
            row: "in plain, now nobody's id",
            from: level.clone(),
            to: secret(&uid(9)),
            texts: Vec::new(),
            kept: vec![uid(9), token.to_owned()],
            deletes_keys: false,
            accepted: "enterKeyAgain env.LEVEL".to_owned(),
        },
        Outside {
            row: "one more",
            from: level.clone(),
            to: format!("{level}, NEW = \"{MARK2}\""),
            texts: vec![("LEVEL", MARK1), ("NEW", MARK2)],
            kept: own.clone(),
            deletes_keys: false,
            accepted: format!("npx | LEVEL={MARK1} | NEW={MARK2} | TOKEN={KEY}"),
        },
        Outside {
            row: "one gone",
            from: format!("{level}, "),
            to: String::new(),
            texts: Vec::new(),
            kept: own,
            deletes_keys: false,
            accepted: format!("npx | TOKEN={KEY}"),
        },
    ]
}

/// T-MCP1-53: a plain value changed outside is held and shown with both texts, a ticked one by its id only; accepted or put back, it counts as a whole.
#[test]
fn t53_a_change_outside() {
    let rows = outside_changes("").len();
    for (n, accepts) in (0..rows).flat_map(|n| [(n, true), (n, false)]) {
        let (w, id, token) = one("t53a", KEY);
        let change = outside_changes(&token).remove(n);
        let row = format!("{}, accepted: {accepts}", change.row);
        let (old, text, entries) = (w.view(&id), w.text(), w.ks.entries());
        let approved = w.book.fingerprint(&pa(), &id);
        w.put(&changed(&text, &id, &change.from, &change.to));

        let status = w.status();
        assert_eq!(status.state, HELD, "{row}: {:?}", status.fault);
        let shown = status.changes.expect("the changes");
        assert_eq!(shown.len(), 1, "{row}");
        let before = shown[0].before.as_ref().expect("the old entry");
        let after = shown[0].after.as_ref().expect("the new entry");
        assert_eq!(env::texts(before), [("LEVEL", MARK1)], "{row}");
        assert_eq!(env::texts(after), change.texts, "{row}");
        let ids = env::shown(after).into_iter().map(|(_, kept)| kept.value_id);
        assert_eq!(ids.collect::<Vec<String>>(), change.kept, "{row}");
        assert_ne!(before.hash, after.hash, "{row}");
        assert_eq!(shown[0].deletes_keys, change.deletes_keys, "{row}");
        assert_eq!(w.ks.entries(), entries, "{row}: nothing deleted yet");
        assert_eq!(w.given(&id), given(MARK1, KEY), "{row}: still in use");
        assert_eq!(w.book.fingerprint(&pa(), &id), approved, "{row}");
        w.swept(&[KEY]);

        if accepts {
            assert_eq!(why(w.book.accept_change(&w.hash())), "ok", "{row}");
            assert_eq!(w.given(&id), change.accepted, "{row}");
            assert_ne!(w.view(&id).hash, old.hash, "{row}");
            assert_ne!(w.book.fingerprint(&pa(), &id), approved, "{row}");
            let is_gone = w.ks.names().is_empty();
            assert_eq!(is_gone, change.deletes_keys, "{row}");
        } else {
            assert_eq!(why(w.book.put_back(&w.hash())), "ok", "{row}");
            assert_eq!(w.text(), text, "{row}");
            assert_eq!(w.view(&id), old, "{row}");
            assert_eq!(w.given(&id), given(MARK1, KEY), "{row}");
            assert_eq!(w.book.fingerprint(&pa(), &id), approved, "{row}");
        }
        w.swept(&[KEY]);
    }
}

/// T-MCP1-53: a plain value changed in the app makes the server a new one, and the same text sent again doesn't.
#[test]
fn t53_a_change_in_the_app() {
    let (w, id, _) = one("t53b", KEY);
    let (hash, approved) = (w.view(&id).hash, w.fingerprint(&id));
    assert_eq!(why(w.edit(&id, &kept(&w.view(&id)))), "ok");
    assert_eq!((w.view(&id).hash, w.fingerprint(&id)), (hash, approved));
    let (hash, approved) = (w.view(&id).hash, w.fingerprint(&id));
    let edited = kept_with(&w, &id, env::in_plain("LEVEL", MARK2));
    assert_eq!(why(w.edit(&id, &edited)), "ok");
    assert_ne!(w.view(&id).hash, hash);
    assert_ne!(w.fingerprint(&id), approved);
    assert_eq!(w.given(&id), given(MARK2, KEY));
}

/// T-MCP1-17: a program whose values all stand in plain needs no key store.
#[test]
fn t17_plain_values_need_no_key_store() {
    let w = W::new("t17b");
    let id = w.add(&with_values(vec![env::in_plain("LEVEL", MARK1)]));
    let mixed = NewToolServer {
        name: "Mixed".to_owned(),
        ..both(MARK1, KEY)
    };
    let mixed = w.add(&mixed);
    w.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
    assert_eq!(w.given(&id), format!("npx | LEVEL={MARK1}"));
    assert_eq!(w.given(&mixed), "keyUnavailable");
}

type Enter = fn(&str, &str) -> NewToolServerEnv;

const TICKS: [(&str, Enter); 2] = [("ticked", env::entered), ("in plain", env::in_plain)];

/// T-MCP1-54: the limits and the forbidden characters are the same with and without the tick, and no refusal repeats the value.
#[test]
fn t54_the_same_limits() {
    let w = W::new("t54a");
    let emojis = |count: usize| "\u{1F511}".repeat(count);
    for (tick, enter) in TICKS {
        for text in [
            long_key(16_384, 54),
            emojis(16_384),
            "a\r\nb".to_owned(),
            String::new(),
        ] {
            let sent = with_values(vec![enter("LEVEL", &text)]);
            let is_ticked = tick == "ticked";
            if text.is_empty() && is_ticked {
                let e = w.book.add(&pa(), &sent).expect_err("an empty secret");
                assert_eq!(said(&e), "env.LEVEL Empty");
                continue;
            }
            let id = w.add(&sent);
            assert!(
                w.given(&id) == format!("npx | LEVEL={text}"),
                "{tick}: {} bytes came back otherwise",
                text.len()
            );
            assert_eq!(why(w.book.remove(&id)), "ok");
        }
        let hundred: Vec<_> = (0..100).map(|n| enter(&format!("V{n}"), "x")).collect();
        let id = w.add(&with_values(hundred.clone()));
        assert_eq!(why(w.book.remove(&id)), "ok");

        let before = w.disk();
        for (text, want) in [
            (long_key(16_385, 54), "env.LEVEL TooLong"),
            (emojis(16_385), "env.LEVEL TooLong"),
            (format!("{MARK1}\0"), "env.LEVEL BadCharacter"),
        ] {
            let sent = with_values(vec![enter("LEVEL", &text)]);
            let e = w.book.add(&pa(), &sent).expect_err("over a limit");
            assert_eq!(said(&e), want, "{tick}");
            let told = format!("{e} {e:?}");
            assert!(!told.contains(&text[..12]), "{tick}: {want} has the value");
        }
        let mut more = hundred;
        more.push(enter("V100", "x"));
        for (values, want) in [
            (more, "env TooMany"),
            (vec![enter("A=B", "x")], "env BadCharacter"),
            (
                vec![enter("Path", "x"), env::entered("PATH", "y")],
                "env.PATH Twice",
            ),
            (
                vec![env::entered("Path", "x"), enter("PATH", "y")],
                "env.PATH Twice",
            ),
        ] {
            let added = w.book.add(&pa(), &with_values(values));
            assert_eq!(why(added), want, "{tick}");
        }
        assert_eq!(w.disk(), before, "{tick}");
    }
}

/// T-MCP1-54: a value in plain doesn't count towards what one server may keep.
#[test]
fn t54_only_kept_values_count_together() {
    let w = W::new("t54b");
    let mut values: Vec<_> = (1..=4)
        .map(|n| env::entered(&format!("KEPT{n}"), &long_key(16_384, n)))
        .collect();
    values.push(env::in_plain("LEVEL", &long_key(16_384, 5)));
    let id = w.add(&with_values(values.clone()));
    assert_eq!(why(w.open(&id)), "ok");
    let before = w.disk();
    values.push(env::entered("ONE_MORE", "x"));
    let over = NewToolServer {
        name: "Over".to_owned(),
        ..with_values(values)
    };
    assert_eq!(why(w.book.add(&pa(), &over)), "values TooLong");
    assert_eq!(w.disk(), before);
}

/// T-MCP1-54 (L3a): a plain value written by hand has the same limits, and a wrong form makes the list unreadable.
#[test]
fn t54_written_by_hand() {
    let w = W::new("t54c");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let text = w.text();
    let quoted = |len: usize| format!("\"{}\"", long_key(len, 54));
    for (row, value, is_taken) in [
        ("a text", "\"a\"".to_owned(), true),
        ("an empty text", "\"\"".to_owned(), true),
        ("the longest", quoted(16_384), true),
        ("too long", quoted(16_385), false),
        ("a NUL", "\"a\\u0000b\"".to_owned(), false),
        ("a number", "5".to_owned(), false),
        ("a list", "[\"a\"]".to_owned(), false),
        ("no secret", "{ text = \"a\" }".to_owned(), false),
        (
            "a secret that is no id",
            "{ secret = \"a\" }".to_owned(),
            false,
        ),
        (
            "a secret that is a number",
            "{ secret = 5 }".to_owned(),
            false,
        ),
    ] {
        let lines = format!("{}\nenv = {{ LEVEL = {value} }}", program_lines("npx"));
        w.put(&format!("{text}{}", entry(9, "S9", &pa(), &lines)));
        let status = w.status();
        let want = if is_taken {
            (HELD, None)
        } else {
            (ToolServersState::Unreadable, Some(Fault::BadEntry))
        };
        assert_eq!((status.state, status.fault), want, "{row}");
        let expected = if is_taken {
            bearer(SITE, KEY)
        } else {
            "unreadable".to_owned()
        };
        assert_eq!(w.given(&id), expected, "{row}");
    }
}
