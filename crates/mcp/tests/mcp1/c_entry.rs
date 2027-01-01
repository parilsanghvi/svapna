//! Names, addresses, headers and keys as entered: T-MCP1-06, 07, 11, 12, 18 and 42.

use svapna_mcp::ToolServerError;
use svapna_protocol::{NewToolServer, ToolServerArg, ToolServerSetup};

use crate::h::*;

/// Every name HTTP or MCP uses itself, and one for each family of them.
pub const RESERVED: [&str; 19] = [
    "Host",
    "Content-Type",
    "Content-Length",
    "Accept",
    "Accept-Language",
    "Connection",
    "Cookie",
    "Mcp-Session-Id",
    "Mcp-Protocol-Version",
    "Transfer-Encoding",
    "TE",
    "Upgrade",
    "Proxy-Authorization",
    "Origin",
    "Last-Event-ID",
    "Keep-Alive",
    "Trailer",
    "Expect",
    "Sec-Fetch-Mode",
];

/// T-MCP1-06: names that could mislead are refused, and one with mixed letters is asked about once.
#[test]
fn t06_names() {
    let w = W::new("t06");
    let _ = w.add(&service("GitHub", SITE, None));
    let before = w.disk();
    let (longest, longer) = ("x".repeat(64), "x".repeat(65));
    for (name, want) in [
        ("", "name Empty"),
        (" \t ", "name Empty"),
        (longer.as_str(), "name TooLong"),
        ("a\nb", "name BadCharacter"),
        ("a\u{202E}b", "name BadCharacter"),
        ("a\u{200B}b", "name BadCharacter"),
        ("a\u{3164}b", "name BadCharacter"),
        ("a\u{FE0F}b", "name BadCharacter"),
        ("a\u{A0}b", "name BadCharacter"),
        ("github", "name NameTaken"),
        ("  GITHUB ", "name NameTaken"),
    ] {
        let refused = w.book.add(&pa(), &service(name, SITE, None));
        assert_eq!(why(refused), want, "{name:?}");
    }
    let odd = "g\u{456}thub";
    match w.book.add(&pa(), &service(odd, SITE, None)) {
        Err(ToolServerError::Refused(refused)) => {
            assert_eq!(refused.letters.as_deref(), Some("\u{456}"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(w.disk(), before);

    let confirmed = NewToolServer {
        confirm_name: true,
        ..service(odd, SITE, None)
    };
    let id = w.add(&confirmed);
    let mut again = kept(&w.view(&id));
    again.all_projects = true;
    assert_eq!(why(w.edit(&id, &again)), "ok", "the same name, not asked");
    let _ = w.add_in(&pb(), &service("GitHub", SITE, None));
    for name in [
        longest.as_str(),
        "\u{41F}\u{440}\u{438}\u{432}\u{435}\u{442}",
        "\u{1F527} Tools",
        "Caf\u{E9}",
        "Cafe\u{301}",
    ] {
        let id = w.add(&service(name, SITE, None));
        assert_eq!(w.view(&id).name, name);
    }
    let id = w.add(&service("  Trimmed \n", SITE, None));
    assert_eq!(w.view(&id).name, "Trimmed");
}

/// T-MCP1-07: `https` anywhere, `http` only to this PC, and no login in an address.
#[test]
fn t07_addresses() {
    let w = W::new("t07");
    for (i, (address, shown)) in [
        (SITE, SITE),
        ("  https://TOOLS.example.test:443/mcp ", SITE),
        ("https://tools.example.test/mcp?", SITE),
        ("http://localhost:4000/mcp", "http://localhost:4000/mcp"),
        ("http://127.0.0.1:4000/", "http://127.0.0.1:4000/"),
        ("http://127.8.9.1:4000/", "http://127.8.9.1:4000/"),
        ("http://[::1]:4000/", "http://[::1]:4000/"),
        ("http://2130706433/", "http://127.0.0.1/"),
        ("http://0x7f.1/", "http://127.0.0.1/"),
    ]
    .into_iter()
    .enumerate()
    {
        let id = w.add(&service(&format!("S{i}"), address, None));
        assert_eq!(address_of(&w.view(&id)), shown, "{address}");
        assert_eq!(w.given(&id), shown, "{address}");
    }
    let before = w.disk();
    let long = format!("{SITE}/{}", "a".repeat(2_048));
    for (address, want) in [
        ("http://tools.example.test/mcp", "address NeedsHttps"),
        ("http://192.168.1.5/mcp", "address NeedsHttps"),
        ("http://0.0.0.0/", "address NeedsHttps"),
        ("http://my-pc/", "address NeedsHttps"),
        ("http://[::ffff:127.0.0.1]/", "address NeedsHttps"),
        ("http://localhost.example.test/", "address NeedsHttps"),
        ("http://127.0.0.1.example.test/", "address"),
        ("http://localhost@example.test/", "address LoginInAddress"),
        ("https://name:pass@example.test/", "address LoginInAddress"),
        (
            "https://tools.example.test/mcp#a",
            "address FragmentInAddress",
        ),
        ("file:///c:/x", "address BadScheme"),
        ("ftp://x/", "address BadScheme"),
        ("ws://x/", "address BadScheme"),
        ("tools.example.test/mcp", "address NotAnAddress"),
        ("", "address Empty"),
        (long.as_str(), "address TooLong"),
    ] {
        let said = why(w.book.add(&pa(), &service("No", address, None)));
        assert!(said.starts_with(want), "{address}: {said}");
    }
    assert_eq!(w.disk(), before);
}

/// T-MCP1-11: what stands after the "?" is kept like a key, and only whoever connects gets it.
#[test]
fn t11_the_part_after_the_question_mark() {
    let w = W::new("t11");
    let whole = format!("{SITE}?token={KEY}&team=blue-herons-7");
    let id = w.add(&service("S1", &whole, None));
    let view = w.view(&id);
    assert_eq!(address_of(&view), SITE);
    assert!(service_values(&view).1.is_some(), "says that there is one");
    assert_eq!(w.ks.holding(KEY).len(), 1);
    assert_eq!(w.given(&id), whole);
    w.swept(&[KEY, "team=blue-herons-7"]);
    assert_eq!(why(w.book.remove(&id)), "ok");
    assert_eq!(w.ks.names(), Vec::<String>::new());
}

/// T-MCP1-12: a ticked argument or path is kept, one without the tick stands in plain, and svapna ticks nothing itself.
#[test]
fn t12_secrets_in_other_places() {
    let w = W::new("t12");
    let joined = format!("--api-key={KEY}");
    let one = w.add(&program("One", "npx", vec![hidden(&joined)], &[]));
    let split = vec![plain("--token"), hidden(KEY)];
    let two = w.add(&program("Two", "npx", split, &[]));
    let path = format!("https://tools.example.test/s/{KEY}/mcp");
    let mut ticked = service("Three", &path, None);
    hide(&mut ticked, true, None);
    let three = w.add(&ticked);
    assert_eq!(w.given(&one), format!("npx | {joined}"));
    assert_eq!(w.given(&two), format!("npx | --token | {KEY}"));
    assert_eq!(w.given(&three), path);
    assert_eq!(address_of(&w.view(&three)), "https://tools.example.test/");
    w.swept(&[KEY]);

    let bare = format!("--api-key={KEY2}");
    let four = w.add(&program("Four", "npx", vec![plain(&bare)], &[]));
    assert!(w.text().contains(&bare), "in plain, as the form says");
    match w.view(&four).setup {
        ToolServerSetup::Program { args, .. } => {
            assert_eq!(args, [ToolServerArg::Text(bare)]);
        }
        ToolServerSetup::Service { .. } => panic!("a program"),
    }
}

/// T-MCP1-18: a key is sent once as `Bearer`, however it was pasted.
#[test]
fn t18_how_a_key_was_pasted() {
    let w = W::new("t18");
    for (i, pasted) in [
        format!("  {KEY}\r\n"),
        format!("Bearer {KEY}"),
        format!("bearer {KEY}"),
        format!("Authorization: Bearer {KEY}"),
        format!("authorization:{KEY}"),
    ]
    .iter()
    .enumerate()
    {
        let id = w.add(&service(&format!("S{i}"), SITE, Some(pasted)));
        assert_eq!(w.given(&id), bearer(SITE, KEY), "row {i}");
    }
    let before = w.disk();
    for (i, (pasted, want)) in [
        (format!("{KEY}\nX-Other: 1"), "key BadCharacter"),
        (format!("{KEY}\u{E9}"), "key BadCharacter"),
        (format!("Bearer {KEY} more"), "key BadCharacter"),
        ("Bearer ".to_owned(), "key Empty"),
        ("Authorization:".to_owned(), "key Empty"),
    ]
    .iter()
    .enumerate()
    {
        let refused = w.book.add(&pa(), &service("No", SITE, Some(pasted)));
        assert_eq!(why(refused), *want, "row {i}");
    }
    assert_eq!(w.disk(), before);
}

/// T-MCP1-42: headers that HTTP or MCP uses itself are refused in any letter case.
#[test]
fn t42_header_names() {
    let w = W::new("t42");
    let before = w.disk();
    let refused = |header: &str| {
        let server = service_with("No", SITE, header, Some(value(KEY)));
        why(w.book.add(&pa(), &server))
    };
    for header in RESERVED {
        for name in [
            header.to_owned(),
            header.to_lowercase(),
            header.to_uppercase(),
        ] {
            assert_eq!(refused(&name), "header ReservedHeader", "{name}");
        }
    }
    let long = "x".repeat(257);
    for (header, want) in [
        ("", "header Empty"),
        ("X Key", "header BadCharacter"),
        ("X:Key", "header BadCharacter"),
        ("X-Key\r\nHost", "header BadCharacter"),
        ("\u{41A}\u{43B}\u{44E}\u{447}", "header BadCharacter"),
        (long.as_str(), "header TooLong"),
    ] {
        assert_eq!(refused(header), want, "{header:?}");
    }
    assert_eq!(w.disk(), before);
    for (i, (header, pasted, sent)) in [
        ("X-Api-Key", KEY.to_owned(), KEY.to_owned()),
        (
            "X-Api-Key",
            format!("Bearer {KEY}"),
            format!("Bearer {KEY}"),
        ),
        ("authorization", KEY.to_owned(), format!("Bearer {KEY}")),
        (
            "Authorization",
            format!("Basic {KEY}=="),
            format!("Basic {KEY}=="),
        ),
    ]
    .iter()
    .enumerate()
    {
        let server = service_with(&format!("S{i}"), SITE, header, Some(value(pasted)));
        let id = w.add(&server);
        assert_eq!(w.given(&id), format!("{SITE} | {header}: {sent}"));
    }
}

/// T-MCP1-42: what a key may hold, and how long it may be.
#[test]
fn t42_keys() {
    let w = W::new("t42b");
    let longest = long_key(16_384, 42);
    let id = w.add(&service("S1", SITE, Some(&longest)));
    assert!(w.given(&id) == bearer(SITE, &longest), "the longest key");
    let before = w.disk();
    for (key, want) in [
        ("   ".to_owned(), "key Empty"),
        (format!("{longest}x"), "key TooLong"),
        (format!("{KEY}\t{KEY2}"), "key BadCharacter"),
        (format!("{KEY}\u{E9}"), "key BadCharacter"),
        (format!("{KEY}\r\n{KEY2}"), "key BadCharacter"),
    ] {
        let server = service_with("No", SITE, "X-Api-Key", Some(value(&key)));
        assert_eq!(why(w.book.add(&pa(), &server)), want);
        let edited = NewToolServer {
            name: "S1".to_owned(),
            ..server
        };
        assert_eq!(why(w.edit(&id, &edited)), want);
    }
    assert_eq!(w.disk(), before);
}
