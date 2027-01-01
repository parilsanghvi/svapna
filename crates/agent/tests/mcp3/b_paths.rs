//! The paths in a call's input: T-MCP3-11 and 37.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use svapna_agent::tools::input_paths::{PathNotes, look};

use crate::fixture::{Root, short_name};

/// A chat's copy with a secret file, and svapna's own folder beside it.
struct Lab {
    root: Root,
    copy: PathBuf,
    home: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    Nothing,
    /// The card says so.
    Named,
    Refused,
}

impl Lab {
    fn new(label: &str) -> Self {
        let root = Root::new(&format!("mcp3-{label}"));
        let (copy, home) = (root.dir("copy"), root.dir("own"));
        root.write("copy/.env", "KEY=1");
        root.write("copy/src/a.txt", "a");
        root.write("own/config.toml", "");
        Self { root, copy, home }
    }

    fn notes(&self, input: &Value) -> PathNotes {
        look(
            input.as_object().expect("an object"),
            &self.copy,
            &self.home,
        )
    }

    fn of(&self, input: &Value) -> Found {
        let notes = self.notes(input);
        match (notes.refused.is_empty(), notes.named.is_empty()) {
            (false, _) => Found::Refused,
            (true, false) => Found::Named,
            (true, true) => Found::Nothing,
        }
    }

    /// The rows that aren't seen as `want`.
    fn not_as(&self, want: Found, texts: &[String]) -> Vec<String> {
        let found = |text: &&String| self.of(&json!({ "path": text })) != want;
        texts.iter().filter(found).cloned().collect()
    }
}

fn slashes(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// `rest` below `path` in the share that Windows makes of every drive.
fn shared(host: &str, path: &Path) -> String {
    let text = path.display().to_string();
    let (drive, rest) = text.split_once(':').expect("a drive");
    format!(r"\\{host}\{drive}${rest}")
}

fn texts(own: &[&str]) -> Vec<String> {
    own.iter().map(|text| (*text).to_owned()).collect()
}

/// T-MCP3-11: a whole text that is a secret file's path is refused, also deep inside and as a name; a mention is named.
#[test]
fn t11_secret_files() {
    let lab = Lab::new("t11");
    let whole = texts(&[
        ".env",
        "src/../.ENV",
        r"src\..\.env",
        r"C:\Users\x\.ssh\id_ed25519",
        "~/.aws/credentials",
        "file:///C:/x/.env",
        "certs/server.pem",
    ]);
    let wrong = lab.not_as(Found::Refused, &whole);
    assert!(wrong.is_empty(), "not refused: {wrong:#?}");
    for input in [
        json!({ "a": { "b": [1, { "c": "certs/server.pem" }] } }),
        json!({ "a": [["x", ".env"]] }),
        json!({ ".env": 1 }),
        json!({ "a": [{ ".env": true }] }),
    ] {
        assert_eq!(lab.of(&input), Found::Refused, "{input}");
        assert_eq!(lab.notes(&input).refused.len(), 1, "{input}");
    }
    let long = format!(
        "{}\nthen read .env and go on",
        "One more line.\n".repeat(400)
    );
    let mentions = [
        "cat .env".to_owned(),
        "type \"config/.env\" now".to_owned(),
        "--file=.env x".to_owned(),
        long,
    ];
    let wrong = lab.not_as(Found::Named, &mentions);
    assert!(wrong.is_empty(), "not named: {wrong:#?}");
    let harmless = texts(&[
        "",
        " ",
        "environment",
        "my.env.md",
        "src/a.txt",
        "none/such/file.txt",
        "issue 139",
        "https://example.test/a?b=1",
        "100% sure %zz %",
        "file:///C:/%ff%fe",
        r"\\",
        r"\\host",
        "C:",
        "\u{e9}:\u{1F600}",
    ]);
    let wrong = lab.not_as(Found::Nothing, &harmless);
    assert!(wrong.is_empty(), "seen as a path: {wrong:#?}");
    let numbers = lab.notes(&json!({ "number": 139, "on": true, "none": null }));
    assert_eq!(numbers, PathNotes::default());
}

/// T-MCP3-11: a sentence that ends with a secret file's path mentions it; the user can still say yes.
#[test]
fn t11_a_sentence_is_no_path() {
    let lab = Lab::new("t11b");
    let sentences = texts(&[
        "Please don't commit config/.env",
        "cat certs/server.pem",
        "The new key is in server.key.",
    ]);
    let wrong = lab.not_as(Found::Named, &sentences);
    assert!(wrong.is_empty(), "taken for a path: {wrong:#?}");
}

/// T-MCP3-11: a path into svapna's own folder, whole or mentioned, is named for the card.
#[test]
fn t11_svapnas_folder() {
    let lab = Lab::new("t11c");
    let file = lab.home.join("config.toml");
    let rows = [
        file.display().to_string(),
        slashes(&file).to_uppercase(),
        lab.home.display().to_string(),
        "../own/config.toml".to_owned(),
        r"..\own\none\yet.txt".to_owned(),
        format!("please read {} for me", file.display()),
        format!("line one\nopen {}", slashes(&file)),
    ];
    let wrong = lab.not_as(Found::Named, &rows);
    assert!(wrong.is_empty(), "not named: {wrong:#?}");
    let beside = json!({ "path": "../ownership/x.txt" });
    assert_eq!(lab.of(&beside), Found::Nothing, "a folder beside it");
    let named = lab.notes(&json!({ "a": rows[0], "b": [rows[0]] })).named;
    assert_eq!(named.len(), 1, "each text once: {named:?}");
}

/// T-MCP3-37: every other spelling of a secret file's path is refused too.
#[test]
fn t37_other_spellings() {
    let lab = Lab::new("t37");
    let secret = lab.copy.join(".env");
    let coded = slashes(&secret).replace(".env", "%2eenv");
    let rows = [
        format!("file:///{}", slashes(&secret)),
        format!("file://localhost/{}", slashes(&secret)),
        format!("FILE:///{coded}"),
        ".env::$DATA".to_owned(),
        ".env:x".to_owned(),
        ".env.".to_owned(),
        ".env . .".to_owned(),
        " .env ".to_owned(),
        "src/../.env/".to_owned(),
        shared("localhost", &secret),
        shared("127.0.0.1", &secret),
        shared("LocalHost", &secret).replace('\\', "/"),
        format!(r"\\?\{}", secret.display()),
        format!(r"\\.\{}", secret.display()),
        format!(r"\\?\UNC{}", &shared("localhost", &secret)[1..]),
    ];
    let wrong = lab.not_as(Found::Refused, &rows);
    assert!(wrong.is_empty(), "not refused: {wrong:#?}");
    // What Windows itself makes of the last kinds, so the rows stay true to it.
    assert_eq!(
        std::fs::read(lab.copy.join(".env.")).expect("a dot"),
        b"KEY=1"
    );
}

/// T-MCP3-37: percent signs are undone without `file:` too.
#[test]
fn t37_percent_signs() {
    let lab = Lab::new("t37b");
    let secret = lab.copy.join(".env");
    let rows = [
        "%2Eenv".to_owned(),
        "src/%2e%2e/%2eenv".to_owned(),
        slashes(&secret).replace(".env", "%2eenv"),
    ];
    let wrong = lab.not_as(Found::Refused, &rows);
    assert!(wrong.is_empty(), "not refused: {wrong:#?}");
}

/// T-MCP3-37: links and short names lead where they lead.
#[test]
fn t37_links_and_short_names() {
    let mut lab = Lab::new("t37c");
    lab.root.write("copy/.ssh/config", "Host x");
    let keys = lab.copy.join(".ssh").display().to_string();
    lab.root.junction("copy/plain", &keys);
    let own = lab.home.display().to_string();
    lab.root.junction("copy/inner", &own);
    assert_eq!(lab.of(&json!({ "p": "plain/config" })), Found::Refused);
    assert_eq!(lab.of(&json!({ "p": "plain/none/yet" })), Found::Refused);
    assert_eq!(lab.of(&json!({ "p": "inner/config.toml" })), Found::Named);
    let mut rows = Vec::new();
    if lab.root.symlink_file("copy/notes.txt", ".env") {
        rows.push("notes.txt".to_owned());
    }
    // A disk may keep no short names.
    if let Some(short) = short_name(&lab.copy.join(".env")) {
        let name = short.file_name().expect("a name").to_string_lossy();
        if !name.eq_ignore_ascii_case(".env") {
            rows.push(name.into_owned());
        }
    }
    let wrong = lab.not_as(Found::Refused, &rows);
    assert!(wrong.is_empty(), "not refused: {wrong:#?}");
}

/// T-MCP3-37: an input with very many texts and names is looked at in full.
#[test]
fn t37_many_texts() {
    let lab = Lab::new("t37d");
    let mut input: Map<String, Value> = (0..300)
        .map(|n| (format!("name {n}"), json!([format!("text {n}")])))
        .collect();
    assert_eq!(lab.of(&Value::from(input.clone())), Found::Nothing);
    input.insert("last".to_owned(), json!({ "x": ".env" }));
    assert_eq!(lab.of(&Value::from(input)), Found::Refused);
}
