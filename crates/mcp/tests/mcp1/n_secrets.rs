//! What memory and dreams may hold none of, as the list of servers gives it: T-432-02 to 05 and 08 to 14 of i426-repairs-tests.md.

use svapna_mcp::ToolServerBook;
use svapna_protocol::{NewToolServer, NewToolServerArg, NewToolServerEnv, NewToolServerSetup};
use svapna_provider::KeyStoreError;

use crate::env;
use crate::h::*;

const LATER: KeyStoreError = KeyStoreError::Unavailable;

/// The secrets in the order of their letters, or `None` while they can't be listed.
fn secrets(book: &ToolServerBook) -> Option<Vec<String>> {
    let all = book.secrets()?;
    let mut all: Vec<String> = all.iter().map(|(_, s)| s.expose().to_owned()).collect();
    all.sort();
    Some(all)
}

fn these(values: &[&str]) -> Vec<String> {
    let mut values: Vec<String> = values.iter().map(|&value| value.to_owned()).collect();
    values.sort();
    values
}

/// Each secret as `name: value`, in the order of their letters.
fn named(book: &ToolServerBook) -> Vec<String> {
    let all = book.secrets().expect("the secrets");
    let lines = all
        .iter()
        .map(|(name, s)| format!("{name}: {}", s.expose()));
    let mut lines: Vec<String> = lines.collect();
    lines.sort();
    lines
}

/// What counts when this is the only server.
fn alone(server: &NewToolServer) -> Vec<String> {
    let w = W::new("t432-alone");
    w.add(server);
    secrets(&w.book).expect("the secrets")
}

fn with_args(name: &str, args: Vec<NewToolServerArg>) -> NewToolServer {
    program(name, "npx", args, &[])
}

fn with_hidden_address(name: &str, address: &str) -> NewToolServer {
    let mut server = service(name, address, None);
    hide(&mut server, true, None);
    server
}

fn with_header(name: &str, sent: NewToolServerEnv) -> NewToolServer {
    with_headers(service(name, SITE, None), vec![sent])
}

fn with_env(name: &str, values: Vec<NewToolServerEnv>) -> NewToolServer {
    let mut server = program(name, "npx", Vec::new(), &[]);
    if let NewToolServerSetup::Program { env, .. } = &mut server.setup {
        *env = values;
    }
    server
}

/// The names of the kept entries of one server.
fn entries_of(w: &W, id: &str) -> Vec<String> {
    let mut names = w.ks.names();
    names.retain(|name| name.contains(id));
    names
}

/// T-432-02: every server of every project counts, on or off, wherever its key goes.
#[test]
fn t02_which_servers() {
    let w = W::new("t432-02");
    assert_eq!(secrets(&w.book), Some(these(&[])), "no server at all");
    let key = |n: u64| long_key(40, n);
    let long = long_key(3_000, 9);
    let off = w.add(&service("Off", SITE, Some(&key(1))));
    w.book.set_on(&off, false).expect("off");
    w.add_in(&pb(), &service("Of another project", SITE, Some(&key(2))));
    let everywhere = NewToolServer {
        all_projects: true,
        ..service("Everywhere", SITE, Some(&key(3)))
    };
    w.add_in(&pb(), &everywhere);
    let other = service_with("Other header", SITE, "X-Api-Key", Some(value(&key(4))));
    w.add(&other);
    w.add(&with_header("Ticked", env::entered("X-Token", &key(5))));
    w.add(&program("Env", "npx", Vec::new(), &[("TOKEN", &key(6))]));
    w.add(&service("In parts", SITE, Some(&long)));
    let all: Vec<String> = (1..=6).map(key).chain([long]).collect();
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    assert_eq!(secrets(&w.book), Some(these(&all)));
    let w = w.restart();
    assert_eq!(secrets(&w.book), Some(these(&all)), "after a start");
    w.swept(&all);
}

/// T-432-03: an address, an argument and a variable without the tick are ordinary words, and so is a value of 7 characters.
#[test]
fn t03_ordinary_words() {
    let w = W::new("t432-03");
    w.add(&service("S1", "https://mcp.example.com/v1/projects", None));
    let mut plain_one = with_env("S2", vec![env::in_plain("LEVEL", "in-plain-QaWsEdRfTgYh")]);
    if let NewToolServerSetup::Program { args, .. } = &mut plain_one.setup {
        args.push(plain("--workspace=in-plain-7"));
    }
    w.add(&plain_one);
    let sent = vec![env::in_plain("X-Team", "in-plain-ZxCvBnMkLp")];
    w.add(&with_headers(service("S3", SITE, None), sent));
    w.add(&program("S4", "npx", Vec::new(), &[("SHORT", "staging")]));
    assert_eq!(secrets(&w.book), Some(these(&[])));

    w.add(&service("Seven", SITE, Some("QaWsEdR")));
    w.add(&service("Eight", SITE, Some("ZxCvBnMk")));
    assert_eq!(secrets(&w.book), Some(these(&["ZxCvBnMk"])));
}

/// T-432-08: a header and a variable go by their own names, with their parts, and everything else by one; so does an old value until the restart.
#[test]
fn t08_names() {
    let w = W::new("t432-08");
    let team = vec![env::entered("X-Team", "Team TEAM-00000001")];
    w.add(&with_headers(service("S1", SITE, Some(KEY)), team));
    let with_var = |value: &str| {
        let args = vec![hidden("--token=ARGUMENT-1"), hidden("ARGUMENT-2")];
        program("S2", "npx", args, &[("NODE_ENV", value)])
    };
    let id = w.add(&with_var("VARIABLE-1"));
    let address = "https://mcp.example.com/team-00000001";
    w.add(&with_hidden_address("S3", address));
    let key = format!("svapna key: {KEY}");
    let mut all = these(&[
        "NODE_ENV: VARIABLE-1",
        "X-Team: TEAM-00000001",
        "X-Team: Team TEAM-00000001",
        "svapna key: --token=ARGUMENT-1",
        "svapna key: /team-00000001",
        "svapna key: ARGUMENT-1",
        "svapna key: ARGUMENT-2",
        "svapna key: team-00000001",
        &key,
    ]);
    assert_eq!(named(&w.book), all);

    assert_eq!(why(w.edit(&id, &with_var("VARIABLE-2"))), "ok");
    all.push("NODE_ENV: VARIABLE-2".to_owned());
    all.sort();
    assert_eq!(named(&w.book), all, "changed");
    assert_eq!(why(w.book.remove(&id)), "ok");
    assert_eq!(named(&w.book), all, "removed");
    let w = w.restart();
    all.retain(|line| !line.contains("NODE_ENV") && !line.contains("ARGUMENT"));
    assert_eq!(named(&w.book), all, "after a start");
}

/// Fails unless what counts is the whole, these parts and nothing else but the longer pieces they stand in.
#[track_caller]
fn assert_parts(server: &NewToolServer, whole: &str, parts: &[&str], pieces: &[&str]) {
    let all = alone(server);
    for part in parts.iter().chain([&whole]) {
        assert!(all.iter().any(|s| s == part), "{whole}: {part}: {all:?}");
    }
    for s in all.iter().map(String::as_str) {
        let is_known = s == whole || parts.contains(&s) || pieces.contains(&s);
        assert!(is_known, "{whole}: {s} isn't secret");
    }
}

/// The same for this text as a service's key and as a further header.
#[track_caller]
fn assert_header(sent: &str, parts: &[&str]) {
    let rest = sent.split_once(' ').map_or("", |(_, rest)| rest.trim());
    let key = service_with("S", SITE, "X-Api-Key", Some(value(sent)));
    assert_parts(&key, sent, parts, &[rest]);
    let header = with_header("S", env::entered("X-Token", sent));
    assert_parts(&header, sent, parts, &[rest]);
}

/// T-432-09: of a key and of a header the whole counts and each word, without a first one that only says what kind it is.
#[test]
fn t09_the_words_of_a_header() {
    const T: &str = "TOKEN-aaaaaaaa";
    for kind in ["Bearer", "bearer", "Whatever", "Api-Token"] {
        assert_header(&format!("{kind} {T}"), &[T]);
        assert_header(&format!("{kind}  {T}"), &[T]);
        assert_header(&format!("{kind} {T}=="), &[&format!("{T}==")]);
        assert_header(&format!("{kind} {T}="), &[&format!("{T}=")]);
    }
    assert_header(T, &[]);
    assert_header("Bearer QaWsEdR", &[]);
    assert_header("ApiKey-v1 TOKEN-aaaaaaaa", &["ApiKey-v1", T]);
    assert_header(
        "Digest first-00000001 second-0000002",
        &["first-00000001", "second-0000002"],
    );
    assert_header("Digest short first-00000001", &["first-00000001"]);
}

/// T-432-09: of `name=value` in a header the value counts, without quotes and what parts it from the next.
#[test]
fn t09_the_values_of_a_header() {
    for sent in [
        "session=SESSION12345; theme=dark",
        "theme=dark; session=SESSION12345",
        "theme=dark; session=SESSION12345; lang=en",
    ] {
        assert_header(sent, &["SESSION12345"]);
    }
    assert_header("Token token=\"abcdefgh12\"", &["abcdefgh12"]);
    assert_header(
        "Digest username=\"someuser1\", response=\"RESPONSE-0001\"",
        &["someuser1", "RESPONSE-0001"],
    );
}

/// T-432-09: so does the value of one that stands alone, or that has no space before the next.
#[test]
fn t09_one_value_alone() {
    assert_header("session=SESSION12345", &["SESSION12345"]);
    assert_header("session=\"SESSION12345\"", &["SESSION12345"]);
    assert_header("session=SESSION12345;theme=dark", &["SESSION12345"]);
    assert_header("theme=dark,session=SESSION12345", &["SESSION12345"]);
    assert_header(
        "Digest response=\"RESPONSE-0001\",nonce=\"NONCE-000001\"",
        &["RESPONSE-0001", "NONCE-000001"],
    );
}

/// T-432-09: of a `Basic` header the password counts and a user name that has a letter and a digit, or the whole text without a colon.
#[test]
fn t09_a_login() {
    let rows: &[(&str, &[&str])] = &[
        // some-user:pass-word-01
        (
            "Basic c29tZS11c2VyOnBhc3Mtd29yZC0wMQ==",
            &["c29tZS11c2VyOnBhc3Mtd29yZC0wMQ==", "pass-word-01"],
        ),
        (
            "basic c29tZS11c2VyOnBhc3Mtd29yZC0wMQ",
            &["c29tZS11c2VyOnBhc3Mtd29yZC0wMQ", "pass-word-01"],
        ),
        // some-user:pass:word-01
        (
            "Basic c29tZS11c2VyOnBhc3M6d29yZC0wMQ==",
            &["c29tZS11c2VyOnBhc3M6d29yZC0wMQ==", "pass:word-01"],
        ),
        // some-user:pass~~~???01, in both alphabets
        (
            "Basic c29tZS11c2VyOnBhc3N+fn4/Pz8wMQ==",
            &["c29tZS11c2VyOnBhc3N+fn4/Pz8wMQ==", "pass~~~???01"],
        ),
        (
            "Basic c29tZS11c2VyOnBhc3N-fn4_Pz8wMQ==",
            &["c29tZS11c2VyOnBhc3N-fn4_Pz8wMQ==", "pass~~~???01"],
        ),
        (
            "Basic c29tZS11c2VyOnBhc3N-fn4_Pz8wMQ",
            &["c29tZS11c2VyOnBhc3N-fn4_Pz8wMQ", "pass~~~???01"],
        ),
        // APIKEY-00000001 with nothing behind the colon, with 7 characters, with a password, and with no colon
        (
            "Basic QVBJS0VZLTAwMDAwMDAxOg==",
            &["QVBJS0VZLTAwMDAwMDAxOg==", "APIKEY-00000001"],
        ),
        (
            "Basic QVBJS0VZLTAwMDAwMDAxOngtc2hvcnQ=",
            &["QVBJS0VZLTAwMDAwMDAxOngtc2hvcnQ=", "APIKEY-00000001"],
        ),
        (
            "Basic QVBJS0VZLTAwMDAwMDAxOnBhc3Mtd29yZC0wMQ==",
            &[
                "QVBJS0VZLTAwMDAwMDAxOnBhc3Mtd29yZC0wMQ==",
                "APIKEY-00000001",
                "pass-word-01",
            ],
        ),
        (
            "Basic QVBJS0VZLTAwMDAwMDAx",
            &["QVBJS0VZLTAwMDAwMDAx", "APIKEY-00000001"],
        ),
        // a user name with no digit, with no letter, and one that is too short
        ("Basic c29tZS11c2VyOg==", &["c29tZS11c2VyOg=="]),
        (
            "Basic MDAwMC0wMDAwMTp4LXNob3J0",
            &["MDAwMC0wMDAwMTp4LXNob3J0"],
        ),
        ("Basic dXNlcjE6cGFzcw==", &["dXNlcjE6cGFzcw=="]),
        // no UTF-8, and no base64
        (
            "Basic //46//4gcGFzcy13b3JkLTAx",
            &["//46//4gcGFzcy13b3JkLTAx"],
        ),
        ("Basic not*base64*at*all", &["not*base64*at*all"]),
    ];
    for (sent, parts) in rows {
        assert_header(sent, parts);
    }
}

/// T-432-09: a header that can't be decoded takes nothing from the list.
#[test]
fn t09_beside_others() {
    let w = W::new("t432-09b");
    w.add(&service("S1", SITE, Some(KEY)));
    let odd = "Basic not*base64*at*all";
    w.add(&with_header("S2", env::entered("X-Token", odd)));
    w.add(&program("S3", "npx", Vec::new(), &[("TOKEN", KEY2)]));
    let all = these(&[KEY, odd, "not*base64*at*all", KEY2]);
    assert_eq!(secrets(&w.book), Some(all));
}

/// T-432-10: of a ticked argument what follows its `=` counts, or the parts of the header that it holds, never a name.
#[test]
fn t10_the_parts_of_an_argument() {
    let login = "Authorization: Basic c29tZS11c2VyOnBhc3Mtd29yZC0wMQ==";
    let rows: &[(&str, &[&str], &[&str])] = &[
        ("--api-key=VALUE-aaaaaa", &["VALUE-aaaaaa"], &[]),
        ("api_token=VALUE-aaaaaa", &["VALUE-aaaaaa"], &[]),
        ("--key=a=bbbbbbbb", &["a=bbbbbbbb"], &["bbbbbbbb"]),
        ("VALUE-aaaaaa", &[], &[]),
        ("say TOKEN-aaaaaaaa twice", &[], &[]),
        ("--api-key=short", &[], &[]),
        ("--api-token=", &[], &[]),
        (
            "Authorization: Bearer TOKEN1234567",
            &["TOKEN1234567"],
            &["Bearer TOKEN1234567"],
        ),
        ("X-Api-Key: VALUE-aaaaaa", &["VALUE-aaaaaa"], &[]),
        (
            "--header=X-Api-Key: VALUE-aaaaaa",
            &["VALUE-aaaaaa"],
            &["X-Api-Key: VALUE-aaaaaa"],
        ),
        (
            "Cookie: session=SESSION12345; theme=dark",
            &["SESSION12345"],
            &[
                "session=SESSION12345; theme=dark",
                "SESSION12345; theme=dark",
                "SESSION12345; theme",
                "theme=dark",
            ],
        ),
        (
            "Cookie:session=SESSION12345",
            &["SESSION12345"],
            &["session=SESSION12345"],
        ),
        (
            "Authorization:Bearer TOKEN1234567",
            &["TOKEN1234567"],
            &["Bearer TOKEN1234567"],
        ),
        ("X-Api-Key:VALUE-aaaaaa", &["VALUE-aaaaaa"], &[]),
        (
            "--header=X-Api-Key:VALUE-aaaaaa",
            &["VALUE-aaaaaa"],
            &["X-Api-Key:VALUE-aaaaaa"],
        ),
        ("--password=SECRETPART: x", &["SECRETPART: x"], &[]),
        ("https://tools.example.test/open-00000001", &[], &[]),
        ("C:\\folders\\open-00000001 first-00000001", &[], &[]),
        (
            login,
            &["pass-word-01", "c29tZS11c2VyOnBhc3Mtd29yZC0wMQ=="],
            &["Basic c29tZS11c2VyOnBhc3Mtd29yZC0wMQ=="],
        ),
    ];
    for (arg, parts, pieces) in rows {
        let server = with_args("S", vec![hidden(arg)]);
        assert_parts(&server, arg, parts, pieces);
        let in_plain = with_args("S", vec![plain(arg)]);
        assert_eq!(alone(&in_plain), these(&[]), "{arg}, no tick");
    }
}

/// T-432-10: a header's name may have an underscore.
#[test]
fn t10_a_name_with_an_underscore() {
    for arg in ["x_api_key: VALUE-aaaaaa", "x_api_key:VALUE-aaaaaa"] {
        let server = with_args("S", vec![hidden(arg)]);
        assert_parts(&server, arg, &["VALUE-aaaaaa"], &[]);
    }
}

/// T-432-11: of a hidden address each piece counts and the value of a named one; without the tick no piece of its path does.
#[test]
fn t11_the_parts_of_an_address() {
    let whole = "/v1/team-00000001/mcp?api_token=QUERY-aaaaaa&mode=x&flag-0000001";
    let address = format!("https://mcp.example.com{whole}");
    let parts = ["team-00000001", "QUERY-aaaaaa", "flag-0000001"];
    assert_parts(
        &with_hidden_address("S", &address),
        whole,
        &parts,
        &["api_token=QUERY-aaaaaa"],
    );
    let all = alone(&service("S", &address, None));
    let is_path = |s: &String| s.contains("team-00000001");
    assert!(!all.iter().any(is_path), "no tick: {all:?}");
    for part in &parts[1..] {
        assert!(all.iter().any(|s| s == part), "no tick: {part}: {all:?}");
    }
}

/// T-432-12: a variable counts as it is, and no part of it.
#[test]
fn t12_a_variable_only_whole() {
    for sent in [
        "postgres://app:pass-word-01@db/main-00001?key=QUERY-aaaaaa",
        "name=VALUE-aaaaaa",
        "Whatever TOKEN-aaaaaaaa",
        "Bearer-TOKEN-aaaaaaaa first-00000001",
        "token=VALUE-aaaaaa first-00000001",
        "session=SESSION12345; theme=dark",
        "Authorization: Bearer TOKEN-aaaaaaaa",
        "first-00000001\r\nsecond-0000002",
    ] {
        let server = program("S", "npx", Vec::new(), &[("NODE_ENV", sent)]);
        assert_eq!(alone(&server), these(&[sent]));
    }
}

/// T-432-12: one that begins as a header does, with `Bearer`, `Basic` or `Token`, counts with its parts, under its own name.
#[test]
fn t12_a_variable_that_is_a_header() {
    let login = "c29tZS11c2VyOnBhc3Mtd29yZC0wMQ==";
    for kind in ["Bearer", "bearer", "TOKEN", "Token", "Basic"] {
        let sent = format!("{kind} TOKEN-aaaaaaaa");
        let server = program("S", "npx", Vec::new(), &[("MY_AUTH", &sent)]);
        assert_parts(&server, &sent, &["TOKEN-aaaaaaaa"], &[]);
    }
    let sent = format!("BASIC {login}");
    let w = W::new("t432-12");
    w.add(&program("S", "npx", Vec::new(), &[("MY_AUTH", &sent)]));
    let whole = format!("MY_AUTH: {sent}");
    let encoded = format!("MY_AUTH: {login}");
    let all = these(&[&whole, &encoded, "MY_AUTH: pass-word-01"]);
    assert_eq!(named(&w.book), all);
}

/// One server for each place a value is kept in, each with one value and what counts of it.
fn of_each_place() -> [(NewToolServer, &'static [&'static str]); 5] {
    let key = value("Bearer KEY-00000001");
    let header = env::entered("X-Token", "Bearer HEADER-00000001");
    let args = vec![hidden("--token=ARGUMENT-1")];
    [
        (
            service_with("S1", SITE, "X-Api-Key", Some(key)),
            &["Bearer KEY-00000001", "KEY-00000001"],
        ),
        (
            with_header("S2", header),
            &["Bearer HEADER-00000001", "HEADER-00000001"],
        ),
        (with_args("S3", args), &["--token=ARGUMENT-1", "ARGUMENT-1"]),
        (
            with_hidden_address("S4", "https://mcp.example.com/team-00000001"),
            &["/team-00000001", "team-00000001"],
        ),
        (
            program("S5", "npx", Vec::new(), &[("NODE_ENV", "VARIABLE-1")]),
            &["VARIABLE-1"],
        ),
    ]
}

/// T-432-13 b to e: while any one value can't be read there is no list, wherever it is kept, and then the whole one again.
#[test]
fn t13_not_now() {
    let w = W::new("t432-13");
    let mut all = Vec::new();
    for (server, counts) in of_each_place() {
        w.add(&server);
        all.extend_from_slice(counts);
    }
    let w = w.restart();
    for nth in 1..=10 {
        w.ks.fail_at(Op::Read, nth, LATER);
        assert_eq!(secrets(&w.book), None, "read {nth}");
        assert_eq!(secrets(&w.book), Some(these(&all)), "after read {nth}");
    }
}

/// T-432-13 a: a value that is gone for good takes its own parts from the list and nothing else.
#[test]
fn t13_gone_for_good() {
    for victim in 0..of_each_place().len() {
        let w = W::new("t432-13b");
        let mut left = Vec::new();
        let mut broken = String::new();
        for (n, (server, counts)) in of_each_place().into_iter().enumerate() {
            let id = w.add(&server);
            if n == victim {
                broken = id;
            } else {
                left.extend_from_slice(counts);
            }
        }
        let parts = entries_of(&w, &broken);
        assert_eq!(parts.len(), 2, "{parts:?}");
        w.ks.tamper(&parts[1], None);
        let w = w.restart();
        assert_eq!(secrets(&w.book), Some(these(&left)), "server {victim}");
    }
}

/// T-432-04 a, b: a value that can't be read now stops the list, wherever its server is; one that is gone for good doesn't.
#[test]
fn t04_now_or_for_good() {
    let w = W::new("t432-04");
    w.add(&service("S1", SITE, Some(KEY)));
    let there = w.add_in(&pb(), &service("S2", SITE, Some(KEY2)));
    let w = w.restart();
    for nth in 1..=4 {
        w.ks.fail_at(Op::Read, nth, LATER);
        assert_eq!(secrets(&w.book), None, "read {nth}");
        assert_eq!(secrets(&w.book), Some(these(&[KEY, KEY2])), "read {nth}");
    }
    let parts = entries_of(&w, &there);
    assert_eq!(parts.len(), 2, "{parts:?}");
    w.ks.tamper(&parts[1], None);
    let w = w.restart();
    assert_eq!(secrets(&w.book), Some(these(&[KEY])), "a part is gone");
    w.ks.tamper(&entries_of(&w, &there)[0], None);
    let w = w.restart();
    assert_eq!(secrets(&w.book), Some(these(&[KEY])), "all of it is gone");
}

/// T-432-04 c: a list that can't be read stops nothing while svapna's own record of it can; without the record there is no list.
#[test]
fn t04_the_list_or_the_record() {
    let w = W::new("t432-04c");
    w.add(&service("S1", SITE, Some(KEY)));
    w.put("not a list [");
    assert_eq!(secrets(&w.book), Some(these(&[KEY])), "the record counts");
    let w = w.restart();
    assert_eq!(secrets(&w.book), Some(these(&[KEY])), "also after a start");
    let record = std::fs::read(w.record_path()).expect("the record");
    let folder = w.record_path();
    std::fs::remove_file(&folder).expect("take it away");
    std::fs::create_dir(&folder).expect("a folder in its place");
    let w = w.restart();
    assert_eq!(secrets(&w.book), None, "no record");
    std::fs::remove_dir(&folder).expect("take it away");
    std::fs::write(&folder, record).expect("put it back");
    assert_eq!(
        secrets(&w.book),
        Some(these(&[KEY])),
        "it can be read again"
    );
}

/// T-432-05: a new key counts at once, and a replaced or removed one until the restart.
#[test]
fn t05_until_the_restart() {
    let w = W::new("t432-05");
    assert_eq!(secrets(&w.book), Some(these(&[])));
    let id = w.add(&service("S1", SITE, Some(KEY)));
    assert_eq!(why(w.edit(&id, &service("S1", SITE, Some(KEY2)))), "ok");
    assert_eq!(
        secrets(&w.book),
        Some(these(&[KEY, KEY2])),
        "nobody asked before"
    );
    assert_eq!(why(w.book.remove(&id)), "ok");
    assert_eq!(w.ks.names(), Vec::<String>::new());
    assert_eq!(secrets(&w.book), Some(these(&[KEY, KEY2])));
    w.swept(&[KEY, KEY2]);
    let w = w.restart();
    assert_eq!(secrets(&w.book), Some(these(&[])), "after a start");
}

/// T-432-05: a server another program takes out of the list counts until the user accepts that, and then until the restart.
#[test]
fn t05_taken_out_outside() {
    let w = W::new("t432-05b");
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let w = w.restart();
    w.put(&without_entry(&w.text(), &id));
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    assert_eq!(w.ks.names(), Vec::<String>::new());
    assert_eq!(secrets(&w.book), Some(these(&[KEY])));
    assert_eq!(secrets(&w.restart().book), Some(these(&[])));
}

/// T-432-05: of two servers that one change takes out, the second's key stays secret also when the first's couldn't be read at that moment.
#[test]
fn t05_beside_one_that_cant_be_read() {
    let w = W::new("t432-05c");
    let first = w.add(&service("S1", SITE, Some(KEY)));
    let second = w.add(&service("S2", SITE, Some(KEY2)));
    let w = w.restart();
    w.put(&without_entry(&without_entry(&w.text(), &first), &second));
    let hash = w.hash();
    w.ks.fail_at(Op::Read, 1, LATER);
    assert_eq!(why(w.book.accept_change(&hash)), "ok");
    w.ks.heal();
    assert_eq!(w.ks.names(), Vec::<String>::new());
    assert_eq!(secrets(&w.book), Some(these(&[KEY2])));
}

/// How a name ends that says that its value is a secret.
const ENDINGS: [&str; 14] = [
    "AUTH",
    "AUTHORIZATION",
    "COOKIE",
    "CREDENTIAL",
    "CREDENTIALS",
    "KEY",
    "PASS",
    "PASSCODE",
    "PASSPHRASE",
    "PASSWD",
    "PASSWORD",
    "PWD",
    "SECRET",
    "TOKEN",
];
const SECRET_WORD: &str = "hunterhunter";
const WORD: &str = "production";
/// `some-user:hunterhunter`.
const LOGIN: &str = "Basic c29tZS11c2VyOmh1bnRlcmh1bnRlcg==";

/// The plain words that count when this is the only server.
fn words_of(server: &NewToolServer) -> Vec<String> {
    let mut all = alone(server);
    all.retain(|s| s.chars().all(|c| c.is_ascii_lowercase()));
    all
}

/// A plain word for each of up to 676 names.
fn word(n: usize) -> String {
    let letter = |n: usize| ('a'..='z').nth(n % 26).expect("a letter");
    format!("hunter{}{}", letter(n / 26), letter(n))
}

/// A server for each place a name can stand in, with a plain word of its own for each of these names.
fn with_names(names: &[String]) -> Vec<(&'static str, NewToolServer)> {
    let each = |line: &dyn Fn(&str, &str) -> String| -> Vec<String> {
        let all = names.iter().enumerate();
        all.map(|(n, name)| line(name, &word(n))).collect()
    };
    let args = |line: &dyn Fn(&str, &str) -> String| {
        with_args("S", each(line).iter().map(|arg| hidden(arg)).collect())
    };
    let values = |before: &str| {
        let all = names.iter().enumerate();
        all.map(|(n, name)| env::entered(&format!("{before}{name}"), &word(n)))
            .collect()
    };
    let asked = each(&|name, word| format!("{name}={word}")).join("&");
    let address = format!("https://mcp.example.com/mcp?{asked}");
    let options = names.iter().enumerate();
    let options = options.flat_map(|(n, name)| [plain(&format!("--{name}")), hidden(&word(n))]);
    vec![
        ("variables", with_env("S", values(""))),
        (
            "headers",
            with_headers(service("S", SITE, None), values("X-")),
        ),
        ("options", args(&|name, word| format!("--{name}={word}"))),
        ("name=value", args(&|name, word| format!("{name}={word}"))),
        ("Name: value", args(&|name, word| format!("{name}: {word}"))),
        ("the argument before", with_args("S", options.collect())),
        ("a hidden address", with_hidden_address("S", &address)),
        ("an address", service("S", &address, None)),
    ]
}

/// T-432-14: a plain word counts when one of its name's words ends as a secret's does, in any case of letters, wherever the name stands.
#[test]
fn t14_names_that_say_so() {
    let capital = |end: &str| format!("{}{}", &end[..1], end[1..].to_lowercase());
    let of_all = |name: &dyn Fn(&str) -> String| ENDINGS.map(name).to_vec();
    let singular = ENDINGS.iter().filter(|end| !end.ends_with('S'));
    let plurals: Vec<String> = singular.map(|end| format!("DB_{end}S")).collect();
    let small_plurals = plurals.iter().map(|name| name.to_lowercase()).collect();
    let others = [
        "API_KEYS",
        "API_KEY2",
        "PASSWORD1",
        "PASSWORD12",
        "apiKey",
        "PGPASSWORD",
        "MONKEY",
        "TOKEN_TYPE",
        "KEY-ID",
        "DB_PASSWORD_2",
    ];
    for names in [
        of_all(&|end| end.to_owned()),
        of_all(&|end| format!("DB_{end}")),
        of_all(&|end| format!("db-{}", end.to_lowercase())),
        of_all(&|end| format!("db{}", capital(end))),
        plurals,
        small_plurals,
        of_all(&|end| format!("DB_{end}2")),
        others.map(str::to_owned).to_vec(),
    ] {
        let all: Vec<String> = (0..names.len()).map(word).collect();
        for (place, server) in with_names(&names) {
            assert_eq!(words_of(&server), all, "{place}: {names:?}");
        }
    }
}

/// T-432-14: and under any other name it doesn't.
#[test]
fn t14_names_that_dont() {
    let names = [
        "NODE_ENV",
        "WORKSPACE",
        "team",
        "AUTHOR",
        "KEYBOARD",
        "PASSPORT",
        "TOKENIZER",
        "SECRETARY",
        "COOKIECUTTER",
        "AUTHORS",
        "AUTHOR2",
        "KEYBOARDS",
        "NODE_ENV2",
    ];
    for (place, server) in with_names(&names.map(str::to_owned)) {
        assert_eq!(words_of(&server), these(&[]), "{place}");
    }
}

/// T-432-14: what isn't small letters only counts whatever its name.
#[test]
fn t14_no_plain_word() {
    for sent in [
        "Production",
        "PRODUCTION",
        "productioN",
        "production1",
        "pre-production",
        "pre_production",
        "pre.production",
        "pre production",
        "/production1",
    ] {
        let mut servers = vec![
            with_env("S", vec![env::entered("NODE_ENV", sent)]),
            with_header("S", env::entered("X-Team", sent)),
            with_args("S", vec![hidden(&format!("--workspace={sent}"))]),
            with_args("S", vec![plain("--workspace"), hidden(sent)]),
        ];
        if !sent.contains([' ', '/']) {
            let address = format!("https://mcp.example.com/v1/{sent}");
            servers.push(with_hidden_address("S", &address));
            let address = format!("https://mcp.example.com/v1?team={sent}");
            servers.push(service("S", &address, None));
        }
        for (n, server) in servers.iter().enumerate() {
            let all = alone(server);
            assert!(all.iter().any(|s| s == sent), "{sent}, {n}: {all:?}");
        }
    }
}

/// T-432-14: a variable and a further header go by their own names, and `name=value` in a header by what stands before its `=`.
#[test]
fn t14_variables_and_headers() {
    let values = [
        ("DB_PASSWORD", SECRET_WORD),
        ("NODE_ENV", WORD),
        ("OLD_PASSWORD", "hunters"),
    ];
    let w = W::new("t432-14v");
    w.add(&program("S", "npx", Vec::new(), &values));
    assert_eq!(named(&w.book), ["DB_PASSWORD: hunterhunter"]);

    let rows: [(&str, &str, &[&str]); 7] = [
        ("X-Auth-Token", SECRET_WORD, &[SECRET_WORD]),
        ("X-Session-Cookie", SECRET_WORD, &[SECRET_WORD]),
        ("X-Team", WORD, &[]),
        ("X-Auth-Token", "Whatever hunterhunter", &[SECRET_WORD]),
        ("X-Team", "Whatever production", &[]),
        ("X-Team", "token=\"hunterhunter\"", &[SECRET_WORD]),
        (
            "X-Team",
            "lang=production,token=hunterhunter",
            &[SECRET_WORD],
        ),
    ];
    for (name, sent, counts) in rows {
        let server = with_header("S", env::entered(name, sent));
        assert_eq!(words_of(&server), these(counts), "{name}: {sent}");
    }
}

/// T-432-14: a slash in front or behind makes no other word of a plain one.
#[test]
fn t14_slashes() {
    for sent in ["/projects", "projects/", "/projects/"] {
        let whole = format!("--path={sent}");
        for (server, counts) in [
            (with_env("S", vec![env::entered("NODE_ENV", sent)]), vec![]),
            (with_header("S", env::entered("X-Team", sent)), vec![]),
            (with_args("S", vec![hidden(&whole)]), vec![whole.as_str()]),
        ] {
            assert_eq!(alone(&server), these(&counts), "{sent}");
        }
    }
    for rest in ["/projects", "/projects/"] {
        let address = format!("https://mcp.example.com{rest}");
        let server = with_hidden_address("S", &address);
        assert_eq!(alone(&server), these(&[]), "{rest}");
    }
    let password = vec![env::entered("DB_PASSWORD", "/hunterhunter")];
    let all = alone(&with_env("S", password));
    assert!(all.iter().any(|s| s == "/hunterhunter"), "{all:?}");
}

/// T-432-14: small letters with accents and of other alphabets are plain too; letters that are neither small nor capital aren't.
#[test]
fn t14_other_letters() {
    for (sent, is_plain) in [
        ("größenwahn", true),
        ("производство", true),
        ("Größenwahn", false),
        ("生产环境生产环境", false),
    ] {
        let ordinary = with_env("S", vec![env::entered("NODE_ENV", sent)]);
        let counts: &[&str] = if is_plain { &[] } else { &[sent] };
        assert_eq!(alone(&ordinary), these(counts), "{sent}");
        let secret = with_env("S", vec![env::entered("DB_PASSWORD", sent)]);
        assert_eq!(alone(&secret), [sent]);
        let option = with_args("S", vec![hidden(&format!("--team={sent}"))]);
        let all = alone(&option);
        assert_eq!(all.iter().any(|s| s == sent), !is_plain, "{all:?}");
    }
}

/// T-432-14: every piece of the server's own key counts, whatever it is called.
#[test]
fn t14_the_pieces_of_the_key() {
    for (sent, counts) in [
        ("Whatever production", &[WORD][..]),
        ("lang=production", &[WORD]),
        ("lang=production; theme=hunterhunter", &[SECRET_WORD, WORD]),
        ("Digest username=\"production\"", &[WORD]),
    ] {
        let server = service_with("S", SITE, "X-Team", Some(value(sent)));
        assert_eq!(words_of(&server), these(counts), "{sent}");
    }
}

/// T-432-14: the server's own key, what follows `Bearer`, `Basic` or `Token`, and a login's password count whatever the name.
#[test]
fn t14_whatever_the_name() {
    for header in ["Authorization", "X-Team"] {
        for (sent, counts) in [(SECRET_WORD, SECRET_WORD), (LOGIN, SECRET_WORD)] {
            let server = service_with("S", SITE, header, Some(value(sent)));
            assert_eq!(words_of(&server), [counts], "{header}: {sent}");
        }
    }
    let mut sent = vec![(LOGIN.to_owned(), SECRET_WORD)];
    for kind in [
        "Bearer", "bearer", "BEARER", "Basic", "basic", "Token", "token",
    ] {
        sent.push((format!("{kind} {WORD}"), WORD));
        sent.push((format!("{kind} team={WORD}"), WORD));
    }
    for (sent, counts) in sent {
        for (place, server) in [
            ("a header", with_header("S", env::entered("X-Team", &sent))),
            (
                "a variable",
                with_env("S", vec![env::entered("NODE_ENV", &sent)]),
            ),
            (
                "an argument",
                with_args("S", vec![hidden(&format!("X-Team: {sent}"))]),
            ),
        ] {
            assert_eq!(words_of(&server), [counts], "{place}: {sent}");
        }
    }
}

/// T-432-14: an argument goes by the name in it, or else by the argument before it when that isn't ticked.
#[test]
fn t14_arguments() {
    for arg in [
        "--api-key=hunterhunter",
        "--db.password=hunterhunter",
        "password=hunterhunter",
        "X-Api-Key: hunterhunter",
        "X-Api-Key:hunterhunter",
        "--header=X-Api-Key: hunterhunter",
        "Cookie: token=hunterhunter",
    ] {
        let server = with_args("S", vec![hidden(arg)]);
        assert_eq!(words_of(&server), [SECRET_WORD], "{arg}");
    }
    for arg in [
        "--workspace=production",
        "X-Team: production",
        "--header=X-Team: production",
    ] {
        for args in [vec![hidden(arg)], vec![plain("--password"), hidden(arg)]] {
            let server = with_args("S", args);
            assert_eq!(words_of(&server), these(&[]), "{arg}");
        }
    }
    let word = || hidden(SECRET_WORD);
    let rows = [
        ("after --password", vec![plain("--password"), word()], true),
        (
            "after --password=x",
            vec![plain("--password=x"), word()],
            true,
        ),
        (
            "after --workspace=x",
            vec![plain("--workspace=x"), word()],
            false,
        ),
        ("the first", vec![word()], false),
        (
            "after --workspace",
            vec![plain("--workspace"), word()],
            false,
        ),
        (
            "two after --password",
            vec![plain("--password"), plain("x"), word()],
            false,
        ),
        (
            "after a ticked --password",
            vec![hidden("--password"), word()],
            false,
        ),
        (
            "before --password",
            vec![word(), plain("--password")],
            false,
        ),
    ];
    for (row, args, is_secret) in rows {
        let counts: &[&str] = if is_secret { &[SECRET_WORD] } else { &[] };
        assert_eq!(words_of(&with_args("S", args)), these(counts), "{row}");
    }
}

/// T-432-14: in a header the name before the `=` counts and not the header's own, which may say that it is a secret.
#[test]
fn t14_the_nearest_name_in_a_header() {
    for (name, sent, counts) in [
        ("X-Auth-Token", "team=production", &[][..]),
        ("X-Session-Cookie", "lang=production", &[]),
        (
            "X-Session-Cookie",
            "lang=production; token=hunterhunter",
            &[SECRET_WORD],
        ),
    ] {
        let server = with_header("S", env::entered(name, sent));
        assert_eq!(words_of(&server), these(counts), "{name}: {sent}");
    }
}

/// T-432-14: so it is for a header in an argument.
#[test]
fn t14_the_nearest_name_in_a_cookie() {
    for (arg, counts) in [
        ("Cookie: lang=production", &[][..]),
        ("--header=Cookie: lang=production", &[]),
        (
            "Cookie: lang=production; token=hunterhunter",
            &[SECRET_WORD],
        ),
    ] {
        let server = with_args("S", vec![hidden(arg)]);
        assert_eq!(words_of(&server), these(counts), "{arg}");
    }
}

/// T-432-14: and for a variable that an option hands on.
#[test]
fn t14_the_nearest_name_in_an_option() {
    for (arg, counts) in [
        ("--env=NODE_ENV=production", &[][..]),
        ("--env=DB_PASSWORD=hunterhunter", &[SECRET_WORD]),
    ] {
        let server = with_args("S", vec![hidden(arg)]);
        assert_eq!(words_of(&server), these(counts), "{arg}");
    }
}

/// T-432-14: the password of a login under a telling name counts, also in the argument after that name; with a space behind the colon it is a header.
#[test]
fn t14_a_login_in_an_argument() {
    const PASSWORD: &str = "swordfish";
    let login = "admin:swordfish";
    let after = |option: &str, arg: &str| vec![plain(option), hidden(arg)];
    let rows: [(Vec<NewToolServerArg>, &[&str]); 10] = [
        (vec![hidden("--password=admin:swordfish")], &[PASSWORD]),
        (vec![hidden("--auth=admin:swordfish")], &[PASSWORD]),
        (after("--auth", login), &[PASSWORD]),
        (after("--password", "X-Team:production"), &[WORD]),
        (after("--password", "X-Team: production"), &[]),
        (vec![hidden("--workspace=admin:swordfish")], &[]),
        (after("--workspace", login), &[]),
        (vec![hidden(login)], &[]),
        (vec![hidden("X-Team:production")], &[]),
        (vec![hidden("--header=X-Team:production")], &[]),
    ];
    for (n, (args, counts)) in rows.into_iter().enumerate() {
        let server = with_args("S", args);
        assert_eq!(words_of(&server), these(counts), "row {n}");
    }
}

/// T-432-14: so does that of a login whose user is an address, or that a variable with a telling name holds.
#[test]
fn t14_other_logins_in_an_argument() {
    let rows = [
        vec![hidden("--auth=me@example.com:swordfish")],
        vec![plain("--auth"), hidden("me@example.com:swordfish")],
        vec![hidden("--env=DB_AUTH=admin:swordfish")],
    ];
    let missed = rows.into_iter().enumerate().filter_map(|(n, args)| {
        let words = words_of(&with_args("S", args));
        (words != ["swordfish"]).then_some(n)
    });
    assert_eq!(missed.collect::<Vec<_>>(), [0; 0], "rows that miss it");
}

/// T-432-14: what an option hands on is a name and its value when it looks so, and else all of it is the value.
#[test]
fn t14_two_equals_signs() {
    for (arg, counts, ordinary) in [
        (
            "--env=NODE_ENV=Abc12345=zz",
            "Abc12345=zz",
            &["NODE_ENV", "Abc12345"][..],
        ),
        ("--password=SECRETPART=x", "SECRETPART", &[]),
    ] {
        let all = alone(&with_args("S", vec![hidden(arg)]));
        assert!(all.iter().any(|s| s == counts), "{arg}: {all:?}");
        let found = all.iter().find(|s| ordinary.contains(&s.as_str()));
        assert_eq!(found, None, "{arg}: {all:?}");
    }
}

/// T-432-14: the name of that variable is no secret.
#[test]
fn t14_the_name_in_an_option() {
    for arg in ["--env=DB_PASSWORD=hunterhunter", "--env=NODE_ENVIRONMENT=x"] {
        let all = alone(&with_args("S", vec![hidden(arg)]));
        for name in ["DB_PASSWORD", "NODE_ENVIRONMENT"] {
            assert!(!all.iter().any(|s| s == name), "{arg}: {all:?}");
        }
    }
}

/// T-432-14: a piece of an address without a name doesn't count, and the value of a named one goes by that name, with the tick and without.
#[test]
fn t14_addresses() {
    let rows: [(&str, &[&str]); 6] = [
        ("/projects", &[]),
        ("/v1/projects?production", &[]),
        ("/v1?team=production", &[]),
        ("/v1?token=hunterhunter", &[SECRET_WORD]),
        ("/v1?api_key=hunterhunter", &[SECRET_WORD]),
        (
            "/v1/projects?team=production&token=hunterhunter",
            &[SECRET_WORD],
        ),
    ];
    for (rest, counts) in rows {
        let address = format!("https://mcp.example.com{rest}");
        let ticked = with_hidden_address("S", &address);
        assert_eq!(words_of(&ticked), these(counts), "{rest}, ticked");
        let server = service("S", &address, None);
        assert_eq!(words_of(&server), these(counts), "{rest}");
    }
}

/// T-432-14: a word with two names counts under the one that says so, in either order.
#[test]
fn t14_two_names() {
    for names in [["NODE_ENV", "APP_SECRET"], ["APP_SECRET", "NODE_ENV"]] {
        let w = W::new("t432-14n");
        w.add(&program(
            "S",
            "npx",
            Vec::new(),
            &names.map(|name| (name, SECRET_WORD)),
        ));
        assert_eq!(named(&w.book), ["APP_SECRET: hunterhunter"], "{names:?}");
    }
}

/// T-432-14: a replaced word goes on as it was until the restart.
#[test]
fn t14_old_words() {
    let with = |mode: &str, password: &str| {
        let values = [("NODE_ENV", mode), ("DB_PASSWORD", password)];
        program("S", "npx", Vec::new(), &values)
    };
    let w = W::new("t432-14o");
    let id = w.add(&with(WORD, SECRET_WORD));
    assert_eq!(why(w.edit(&id, &with("staging", "NEW-00000001"))), "ok");
    let now = "DB_PASSWORD: NEW-00000001";
    assert_eq!(named(&w.book), [now, "DB_PASSWORD: hunterhunter"]);
    assert_eq!(named(&w.restart().book), [now]);
}
