//! The words of a running tool line (UI-2 TL1, TL2): U2-45 to U2-49.

use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::tools::label;

const ROOT: &str = r"C:\w";

const HOSTILE: &str = "a\u{202e}b\u{200b}<img src=x onerror=alert(1)> [c](http://x)";

fn of(tool: &str, args: &Value) -> String {
    let args = args.as_object().expect("arguments");
    label(tool, args, Path::new(ROOT))
}

fn path(raw: &str) -> String {
    of("read_file", &json!({ "path": raw }))
}

fn command(raw: &str) -> String {
    of("run_shell", &json!({ "command": raw }))
}

fn pattern(raw: &str) -> String {
    of("search", &json!({ "pattern": raw }))
}

/// Each tool's plain words, which the window keeps for calls stored before labels.
const PLAIN: [(&str, &str); 7] = [
    ("edit_file", "Editing a file…"),
    ("write_file", "Writing a file…"),
    ("read_file", "Reading a file…"),
    ("list", "Listing a folder…"),
    ("search", "Searching…"),
    ("run_shell", "Running a command…"),
    ("finish_task", "Finishing the task…"),
];

const UNKNOWN: &str = "Using a tool…";

/// U2-45 (TL1, TL2): each tool's verb and its own argument, and nothing of the others.
#[test]
fn u45_each_tool() {
    for (tool, args, want) in [
        (
            "edit_file",
            json!({ "path": "src/model.rs", "old_string": "OLD", "new_string": "NEW" }),
            "Editing src/model.rs…",
        ),
        (
            "write_file",
            json!({ "path": "a.ts", "content": "CONTENT" }),
            "Writing a.ts…",
        ),
        (
            "read_file",
            json!({ "path": "a.ts", "offset": 3 }),
            "Reading a.ts…",
        ),
        ("list", json!({ "path": "src" }), "Listing src…"),
        (
            "search",
            json!({ "pattern": "useVirtualizer", "path": "src" }),
            "Searching for useVirtualizer…",
        ),
        (
            "run_shell",
            json!({ "command": "pnpm test", "description": "Runs the tests" }),
            "Running pnpm test…",
        ),
    ] {
        assert_eq!(of(tool, &args), want, "{tool}");
    }
}

/// U2-46 (TL2, Q8): 60 characters of the argument, a command and a pattern cut at the end, a path at the front.
#[test]
fn u46_the_cut() {
    let sixty = "c".repeat(60);
    assert_eq!(command(&sixty), format!("Running {sixty}…"));
    for n in [61, 500] {
        assert_eq!(command(&"c".repeat(n)), format!("Running {sixty}…"), "{n}");
        assert_eq!(
            pattern(&"c".repeat(n)),
            format!("Searching for {sixty}…"),
            "{n}"
        );
    }
    let most = "a".repeat(59);
    assert_eq!(
        command(&format!("{most}🙂 more")),
        format!("Running {most}🙂…")
    );
    assert_eq!(command("wait…"), "Running wait…");

    let whole = format!("{}/model.rs", "d".repeat(51));
    assert_eq!(whole.chars().count(), 60);
    assert_eq!(path(&whole), format!("Reading {whole}…"));
    for n in [52, 291] {
        let long = format!("{}/model.rs", "d".repeat(n));
        assert_eq!(path(&long), format!("Reading …{whole}…"), "{n}");
    }
    let name = "n".repeat(100);
    assert_eq!(
        path(&format!("src/{name}")),
        format!("Reading …{}…", "n".repeat(60))
    );
}

/// U2-46 (TL2): line breaks and tabs are spaces before the cut.
#[test]
fn u46_one_line() {
    for got in [command("a\r\n\tb"), pattern("a\r\n\tb"), path("a\r\n\tb")] {
        assert!(got.ends_with("a   b…"), "{got:?}");
    }
    let most = "a".repeat(58);
    assert_eq!(
        command(&format!("{most}\nbcd")),
        format!("Running {most} b…")
    );
}

/// U2-47 (TL2): a path in the workspace is relative with forward slashes, any other as given.
#[test]
fn u47_paths() {
    for (raw, shown) in [
        ("src/a.ts", "src/a.ts"),
        (r"src\a.ts", "src/a.ts"),
        ("./src/a.ts", "src/a.ts"),
        (r".\src\a.ts", "src/a.ts"),
        (r"C:\w\src\a.ts", "src/a.ts"),
        ("C:/w/src/a.ts", "src/a.ts"),
        (r"c:\w\src\a.ts", "src/a.ts"),
        (r"C:\W\src\A.ts", "src/A.ts"),
        (r"C:\x\a.ts", r"C:\x\a.ts"),
        (r"D:\w\a.ts", r"D:\w\a.ts"),
        (r"..\x", r"..\x"),
        (r"C:\w2\a", r"C:\w2\a"),
    ] {
        assert_eq!(path(raw), format!("Reading {shown}…"), "{raw}");
    }
    for raw in [".", "./", r"C:\w", r"C:\w\"] {
        let got = of("list", &json!({ "path": raw }));
        assert_eq!(got, "Listing .…", "{raw}");
    }
}

/// U2-47 (TL2): an absolute path with `..` in it shows as given.
#[test]
fn u47_an_absolute_path_that_climbs_out() {
    for raw in [r"C:\w\..\x", "C:/w/src/../../x", r"C:\w\src\..\a.ts"] {
        assert_eq!(path(raw), format!("Reading {raw}…"));
    }
}

/// U2-48 (TL2): nothing to name gives the tool's plain words.
#[test]
fn u48_nothing_to_name() {
    let field = |tool: &str| match tool {
        "search" => "pattern",
        "run_shell" => "command",
        _ => "path",
    };
    for (tool, plain) in PLAIN {
        assert_eq!(of(tool, &json!({})), plain, "{tool}");
        for value in [
            json!(""),
            json!(" \t \r\n"),
            json!(7),
            json!(["a"]),
            json!({ "a": 1 }),
            json!(true),
            Value::Null,
        ] {
            let mut args = json!({});
            args[field(tool)] = value.clone();
            assert_eq!(of(tool, &args), plain, "{tool} {value}");
        }
    }
    for tool in [
        "propose_project_config",
        "read_memory",
        HOSTILE,
        "",
        "Edit_File",
    ] {
        let got = of(tool, &json!({ "path": "a.ts", "command": "x" }));
        assert_eq!(got, UNKNOWN, "{tool}");
    }
}

/// U2-48 (TL2): the window's own words for calls without a label are these strings.
#[test]
fn u48_the_windows_words() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/model/copy.ts");
    let copy = std::fs::read_to_string(file).expect("copy.ts");
    for (tool, plain) in PLAIN {
        assert!(copy.contains(&format!("  {tool}: \"{plain}\",")), "{tool}");
    }
    assert!(copy.contains(&format!("?? \"{UNKNOWN}\"")));
}

/// U2-49 (TL2, P2.3 R1): in a command control and bidi characters are spaces; in a path the control characters are.
#[test]
fn u49_hostile_arguments() {
    let flat = "a b\u{200b}<img src=x onerror=alert(1)> [c](http://x)";
    assert_eq!(command(HOSTILE), format!("Running {flat}…"));
    assert_eq!(command("x\u{0}y\u{2066}z"), "Running x y z…");
    assert_eq!(command("\u{202e}\u{2066}\u{0}"), "Running a command…");
    assert_eq!(path("a\u{0}b.txt"), "Reading a b.txt…");
    let html = "<img onerror=x>.md";
    assert_eq!(path(html), format!("Reading {html}…"));
}
