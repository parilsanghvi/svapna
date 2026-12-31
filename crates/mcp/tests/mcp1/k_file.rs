//! Files that can't be used, and the limits: T-MCP1-26, 44 and 45.

use svapna_protocol::{ToolServersFault as Fault, ToolServersState};

use crate::disk::locked;
use crate::env;
use crate::h::*;

const OK: ToolServersState = ToolServersState::Ok;
const HELD: ToolServersState = ToolServersState::ChangedOutside;
const BAD: ToolServersState = ToolServersState::Unreadable;

const MB: usize = 1024 * 1024;

/// Every change but putBack is refused, and nothing on the disk moves.
#[track_caller]
fn refuses_all(w: &W, id: &str, row: &str) {
    let before = w.disk();
    assert_eq!(w.given(id), "unreadable", "{row}");
    assert_eq!(w.book.servers(&pa()), Vec::<(String, String)>::new());
    let shown = w.view(id);
    let hash = w.status().hash.unwrap_or_default();
    for (what, outcome) in [
        (
            "add",
            w.book
                .add(&pa(), &service("New", SITE, Some(KEY2)))
                .map(drop),
        ),
        (
            "edit",
            w.book.edit(id, &shown.hash, &service("New", SITE, None)),
        ),
        ("off", w.book.set_on(id, false)),
        ("remove", w.book.remove(id)),
        ("remove another", w.book.remove(&uid(77))),
        ("accept", w.book.accept_change(&hash)),
    ] {
        assert_eq!(why(outcome), "unreadable", "{row}: {what}");
    }
    assert_eq!(w.disk(), before, "{row}");
}

/// T-MCP1-26: a damaged list costs no server and no key, over a restart too.
#[test]
fn t26_a_damaged_list() {
    let mut w = W::new("t26");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let text = w.text();
    let twice = entry_of(&id, "Twin", &pa(), &service_lines(SITE));
    let cut = text.rfind("createdAt").expect("the last line") + 4;
    for (row, bad, fault) in [
        ("not valid", "v = 1\n[[server\n".to_owned(), Fault::NotToml),
        ("cut off", text[..cut].to_owned(), Fault::NotToml),
        ("empty", String::new(), Fault::Empty),
        (
            "a newer version",
            text.replacen("v = 1", "v = 2", 1),
            Fault::OtherVersion,
        ),
        (
            "no version",
            text.replacen("v = 1", "", 1),
            Fault::OtherVersion,
        ),
        ("an id twice", format!("{text}{twice}"), Fault::BadEntry),
    ] {
        w.put(&bad);
        for _ in 0..2 {
            let status = w.status();
            assert_eq!((status.state, status.fault), (BAD, Some(fault)), "{row}");
            assert_eq!(status.changes, None, "{row}");
            refuses_all(&w, &id, row);
            w = w.restart();
        }
        assert_eq!(w.text(), bad, "{row}");
        w.put(&text);
        assert_eq!(w.state(), OK, "{row}");
        assert_eq!(w.given(&id), bearer(SITE, KEY), "{row}");
    }
    let lock = locked(&w.list_path());
    assert_eq!(w.status().fault, Some(Fault::CannotOpen));
    assert_eq!(w.given(&id), "unreadable");
    drop(lock);
    assert_eq!(w.given(&id), bearer(SITE, KEY));
}

/// T-MCP1-44: one entry that breaks a rule makes the whole file unreadable.
#[test]
fn t44_a_wrong_entry() {
    let w = W::new("t44a");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let text = w.text();
    let good = entry(9, "S9", &pa(), &service_lines(SITE));
    let with = |from: &str, to: &str| {
        assert_eq!(good.matches(from).count(), 1, "{from}");
        good.replace(from, to)
    };
    let at = |address: &str| entry(9, "S9", &pa(), &service_lines(address));
    let run = |lines: &str| {
        let lines = format!("{}\n{lines}", program_lines("npx"));
        entry(9, "S9", &pa(), &lines)
    };
    let id_line = format!("id = \"{}\"\n", uid(9));
    let long = format!("{SITE}/{}", "a".repeat(2_048));
    let mut rows = vec![
        ("no id", with(&id_line, "")),
        ("an id in capitals", with(&uid(9), &uid(9).to_uppercase())),
        ("an id that is a word", with(&uid(9), "s9")),
        ("a number as name", with("name = \"S9\"", "name = 9")),
        ("no name", with("name = \"S9\"\n", "")),
        ("a kind", with("\"service\"", "\"robot\"")),
        ("the switch as text", with("on = true", "on = \"yes\"")),
        ("the name twice", with("\"S9\"", "\"s1\"")),
        ("a hidden character", with("\"S9\"", "\"S\\u202E9\"")),
        (
            "a long name",
            with("\"S9\"", &format!("\"{}\"", "x".repeat(65))),
        ),
        ("a question mark", at(&format!("{SITE}?a=b"))),
        ("a fragment", at(&format!("{SITE}#a"))),
        ("a login", at("https://name:pass@tools.example.test/mcp")),
        ("http", at("http://192.168.1.5/mcp")),
        ("a long address", at(&long)),
        ("a header of HTTP", with("\"Authorization\"", "\"Cookie\"")),
        ("a broken header", with("\"Authorization\"", "\"X Key\"")),
        ("a key that is no id", format!("{good}key = \"abc\"\n")),
        ("an argument with NUL", run("args = [\"a\\u0000\"]")),
        ("an argument with a line", run("args = [\"a\\nb\"]")),
        ("an argument as number", run("args = [1]")),
        (
            "a value's name",
            run(&format!("env = {{ \"A=B\" = \"{}\" }}", uid(5))),
        ),
        (
            "a value's name twice",
            run(&env::line(&[("Path", &uid(5)), ("PATH", &uid(6))])),
        ),
        (
            "a kept value without an id",
            run(&env::line(&[("TOKEN", "in-plain")])),
        ),
        (
            "101 arguments",
            run(&format!("args = [{}]", "\"a\", ".repeat(101))),
        ),
    ];
    let paths = [r"tools\server.exe", r"\\host\share\x.exe", "C:x.exe"];
    for path in paths {
        rows.push((path, entry(9, "S9", &pa(), &program_lines(path))));
    }
    for (row, wrong) in rows {
        w.put(&format!("{text}{wrong}"));
        let status = w.status();
        assert_eq!(
            (status.state, status.fault),
            (BAD, Some(Fault::BadEntry)),
            "{row}"
        );
        refuses_all(&w, &id, row);
    }
    for (row, body) in [
        ("one table", good.replace("[[server]]", "[server]")),
        ("a list of tables in line", "server = []\n".to_owned()),
    ] {
        w.put(&format!("v = 1\n{body}"));
        assert_eq!(w.status().fault, Some(Fault::BadEntry), "{row}");
    }
    w.put(&text);
    assert_eq!(w.given(&id), bearer(SITE, KEY));
}

/// T-MCP1-44: what stays readable and is held.
#[test]
fn t44_what_is_no_fault() {
    let w = W::new("t44b");
    let id = w.add(&service("S1", HERE, Some(KEY)));
    let text = w.text();
    let good = entry(9, "S9", &pa(), &service_lines(SITE));
    let run = entry(9, "S9", &pa(), &program_lines("npx"));
    for (row, new) in [
        (
            "an unknown field",
            good.replace("on = true", "on = true\nretries = 3"),
        ),
        (
            "the name in another project",
            entry(9, "S1", &pb(), &service_lines(SITE)),
        ),
        ("mixed letters", good.replace("\"S9\"", "\"g\u{456}thub\"")),
        (
            "a table of values",
            format!("{run}[server.env]\nTOKEN = {{ secret = \"{}\" }}\n", uid(5)),
        ),
    ] {
        w.put(&format!("{text}{new}"));
        assert_eq!(w.state(), HELD, "{row}: {:?}", w.status().fault);
        assert_eq!(w.given(&id), bearer(HERE, KEY), "{row}");
        assert_eq!(w.given(&uid(9)), "offOrGone", "{row}");
    }
    w.put(&changed(&text, &id, HERE, "https://LOCALHOST:4000/mcp"));
    assert_eq!(w.state(), HELD);
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    assert_eq!(w.given(&id), bearer(HERE, KEY), "the same address");
}

/// T-MCP1-44 (L1): a service without a `header` line has the default one.
#[test]
fn t44_the_default_header() {
    let w = W::new("t44c");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    w.put(&changed(&w.text(), &id, "header = \"Authorization\"\n", ""));
    assert_eq!(w.state(), HELD, "{:?}", w.status().fault);
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    assert_eq!(w.given(&id), bearer(SITE, KEY));
}

/// A list of `count` servers written by hand.
fn many(count: u32) -> String {
    let entries = (1..=count).map(|n| {
        let lines = service_lines(SITE);
        entry(n, &format!("Many {n}"), &pa(), &lines)
    });
    std::iter::once("v = 1\n".to_owned())
        .chain(entries)
        .collect()
}

/// T-MCP1-45: 100 servers and no more, by the app or by hand.
#[test]
fn t45_a_hundred_servers() {
    let w = W::new("t45a");
    w.put(&many(99));
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    let _ = w.add(&service("The 100th", SITE, None));
    let before = w.disk();
    let one_more = w.book.add(&pa(), &service("The 101st", SITE, Some(KEY)));
    assert_eq!(why(one_more), "servers TooMany");
    assert_eq!(w.disk(), before);
    w.put(&many(101));
    let status = w.status();
    assert_eq!((status.state, status.fault), (BAD, Some(Fault::TooLarge)));
}

/// T-MCP1-45: a list over 1 MB is refused with its limit, and one by hand is unreadable.
#[test]
fn t45_a_large_list() {
    let w = W::new("t45b");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let before = w.disk();
    let mut args = vec![plain(&"a".repeat(16_384)); 65];
    args.push(hidden(KEY2));
    let large = w.book.add(&pa(), &program("Large", "npx", args, &[]));
    assert_eq!(why(large), "file TooLong");
    assert_eq!(w.disk(), before);
    let text = w.text();
    let filler = |size: usize| format!("{text}#{}\n", "a".repeat(size - text.len() - 2));
    w.put(&filler(MB));
    assert_eq!(w.state(), HELD, "1 MB is taken");
    w.put(&filler(MB + 1));
    let status = w.status();
    assert_eq!((status.state, status.fault), (BAD, Some(Fault::TooLarge)));
    refuses_all(&w, &id, "over 1 MB");
}

/// T-MCP1-45 (R1): a record over 8 MB counts as nothing accepted yet.
#[test]
fn t45_a_large_record() {
    let w = W::new("t45c");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let mut record = std::fs::read(w.record_path()).expect("the record");
    record.resize(8 * MB + 1, b' ');
    std::fs::write(w.record_path(), &record).expect("the record");
    let w = w.restart();
    assert_eq!(w.state(), HELD);
    assert_eq!(w.given(&id), "offOrGone");
    assert_eq!(w.ks.holding(KEY).len(), 1);
}

/// T-MCP1-45: svapna never writes a list it can't read itself, whatever was entered.
#[test]
fn t45_what_svapna_writes_it_can_read() {
    let w = W::new("t45d");
    let growing = format!("{SITE}/{}", "\u{E9}".repeat(1_000));
    let mut ticked = service("Hidden", &growing, None);
    hide(&mut ticked, true, None);
    for server in [service("Shown", &growing, None), ticked] {
        let before = w.disk();
        let refused = w.book.add(&pa(), &server);
        assert_eq!(why(refused), "address TooLong", "over 2,048 as stored");
        assert_eq!(w.disk(), before);
    }
    let odd = "quo\"te back\\slash 'tick' # [[server]]";
    let args = vec![plain(odd), plain("tab\there"), hidden(odd)];
    let id = w.add(&program(
        odd,
        r"C:\a b\c'd.exe",
        args,
        &[("A.B \"C\"", odd)],
    ));
    let _ = w.add(&service("Bare", &format!("{SITE}?"), None));
    let w = w.restart();
    assert_eq!(w.state(), OK);
    let want = format!("C:\\a b\\c'd.exe | {odd} | tab\there | {odd} | A.B \"C\"={odd}");
    assert_eq!(w.given(&id), want);
    assert_eq!(w.view(&id).name, odd);
}
