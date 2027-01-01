//! Commands, arguments and environment values as entered: T-MCP1-43.

use svapna_protocol::{NewToolServer, NewToolServerArg, NewToolServerSetup};
use svapna_provider::KeyStoreError;

use crate::env;
use crate::h::*;

const TOO_LONG: usize = 16_385;

fn tried(w: &W, server: &NewToolServer) -> String {
    why(w.book.add(&pa(), server))
}

fn with_env(values: &[(&str, &str)]) -> NewToolServer {
    program("P", "npx", Vec::new(), values)
}

/// T-MCP1-43 (C4): a bare name or a full path, never one that starts from the folder it runs in.
#[test]
fn t43_commands() {
    let w = W::new("t43a");
    let longest = format!("C:\\{}", "a".repeat(2_045));
    for (i, command) in [
        "npx",
        "npx.cmd",
        r"C:\Program Files\nodejs\node.exe",
        "C:/Tools/server.exe",
        longest.as_str(),
    ]
    .iter()
    .enumerate()
    {
        let id = w.add(&program(&format!("P{i}"), command, Vec::new(), &[]));
        assert_eq!(w.given(&id), *command);
    }
    let before = w.disk();
    let longer = format!("{longest}a");
    for (command, want) in [
        (r".\server.exe", "command NotABareNameOrFullPath"),
        (r"tools\server.exe", "command NotABareNameOrFullPath"),
        ("tools/server.exe", "command NotABareNameOrFullPath"),
        (r"..\server.exe", "command NotABareNameOrFullPath"),
        ("..", "command NotABareNameOrFullPath"),
        (r"\Tools\server.exe", "command NotABareNameOrFullPath"),
        ("C:server.exe", "command NotABareNameOrFullPath"),
        (r"\\host\share\server.exe", "command NotABareNameOrFullPath"),
        ("//host/share/server.exe", "command NotABareNameOrFullPath"),
        (r"\\.\C:\Tools\server.exe", "command NotABareNameOrFullPath"),
        (r"\\?\C:\Tools\server.exe", "command "),
        ("npx\0", "command BadCharacter"),
        ("npx\nmore", "command BadCharacter"),
        ("\"npx\"", "command BadCharacter"),
        (" ", "command Empty"),
        (longer.as_str(), "command TooLong"),
    ] {
        let said = tried(&w, &program("No", command, Vec::new(), &[]));
        assert!(said.starts_with(want), "{command:?}: {said}");
    }
    assert_eq!(w.disk(), before);
}

/// T-MCP1-43 (C4): arguments, in plain and hidden.
#[test]
fn t43_arguments() {
    let w = W::new("t43b");
    let (longest, longer) = (long_key(16_384, 1), long_key(TOO_LONG, 1));
    let args = vec![plain(""), plain(&longest), hidden(&longest)];
    let id = w.add(&program("Long", "npx", args, &[]));
    assert_eq!(w.given(&id), format!("npx |  | {longest} | {longest}"));
    let hundred = vec![plain("a"); 100];
    let _ = w.add(&program("Hundred", "npx", hundred, &[]));
    let before = w.disk();
    let mut rows = vec![
        (vec![plain("a"); 101], "args TooMany"),
        (vec![hidden("")], "args.0 Empty"),
    ];
    for (text, want) in [
        (longer.as_str(), "args.1 TooLong"),
        ("a\0b", "args.1 BadCharacter"),
        ("a\nb", "args.1 BadCharacter"),
        ("a\rb", "args.1 BadCharacter"),
    ] {
        rows.push((vec![plain("a"), plain(text)], want));
        rows.push((vec![plain("a"), hidden(text)], want));
    }
    for (args, want) in rows {
        assert_eq!(tried(&w, &program("No", "npx", args, &[])), want);
    }
    assert_eq!(w.disk(), before);
}

/// T-MCP1-43 (C4): environment values and their names.
#[test]
fn t43_environment() {
    let w = W::new("t43c");
    let (longest, longer) = (long_key(16_384, 2), long_key(TOO_LONG, 2));
    let (name, long_name) = ("N".repeat(256), "N".repeat(257));
    let taken = [
        ("LINES", "a\r\nb\u{E9}"),
        ("LONG", longest.as_str()),
        (name.as_str(), "x"),
    ];
    let id = w.add(&with_env(&taken));
    let want = format!("npx | LINES=a\r\nb\u{E9} | LONG={longest} | {name}=x");
    assert_eq!(w.given(&id), want);
    let names: Vec<String> = (0..101).map(|i| format!("V{i}")).collect();
    let many: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "x")).collect();
    let hundred = NewToolServer {
        name: "Hundred".to_owned(),
        ..with_env(&many[..100])
    };
    let _ = w.add(&hundred);
    let before = w.disk();
    let rows: [(&[(&str, &str)], &str); 10] = [
        (&[("A=B", "x")], "env BadCharacter"),
        (&[("A\0", "x")], "env BadCharacter"),
        (&[("A\n", "x")], "env BadCharacter"),
        (&[("", "x")], "env Empty"),
        (&[(long_name.as_str(), "x")], "env TooLong"),
        (&[("Path", "x"), ("PATH", "y")], "env.PATH Twice"),
        (&[("TOKEN", "a\0b")], "env.TOKEN BadCharacter"),
        (&[("TOKEN", "")], "env.TOKEN Empty"),
        (&[("TOKEN", longer.as_str())], "env.TOKEN TooLong"),
        (&many, "env TooMany"),
    ];
    for (values, want) in rows {
        let server = NewToolServer {
            name: "No".to_owned(),
            ..with_env(values)
        };
        assert_eq!(tried(&w, &server), want);
    }
    assert_eq!(w.disk(), before);
}

/// Four hidden arguments of 16,384 characters: all that one server may keep.
fn full() -> Vec<NewToolServerArg> {
    (1..=4).map(|n| hidden(&long_key(16_384, n))).collect()
}

/// T-MCP1-43 (C4): one server's hidden values together, the kept ones counted too.
#[test]
fn t43_all_values_of_one_server() {
    let w = W::new("t43d");
    let before = w.disk();
    let over = program("P", "npx", full(), &[("TOKEN", "x")]);
    assert_eq!(tried(&w, &over), "values TooLong");
    assert_eq!(w.disk(), before);
    let id = w.add(&program("P", "npx", full(), &[]));

    let before = w.disk();
    let mut edited = kept(&w.view(&id));
    if let NewToolServerSetup::Program { env, .. } = &mut edited.setup {
        env.push(env::entered("TOKEN", "x"));
    }
    assert_eq!(why(w.edit(&id, &edited)), "values TooLong");
    let base = w.view(&id).hash;
    w.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
    let refused = w.book.edit(&id, &base, &edited);
    assert_eq!(why(refused), "keyUnavailable");
    assert_eq!(w.disk(), before);

    let renamed = NewToolServer {
        name: "Renamed".to_owned(),
        ..kept(&w.view(&id))
    };
    let _ = w.ks.take_calls();
    assert_eq!(why(w.book.edit(&id, &base, &renamed)), "ok");
    assert_eq!(w.ks.take_calls().len(), 0, "a rename needs no key");
    w.ks.heal();
    assert!(w.given(&id).starts_with("npx | TESTONLY-key-"));
}
