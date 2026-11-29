//! `search` (P1.4 A8, R1, R2, H27, H28): T-P1.4-102 to 106.

use serde_json::json;

use crate::fixture::Root;
use crate::support::{T, context, matches, obj};

/// T-P1.4-102: `path:line: text`, case-insensitive by default, files in
/// `list` order, CR dropped.
#[test]
fn t102_format_case_order() {
    let t = T::new("t102");
    t.f.write("b.txt", "Hello one\r\nnothing\r\nhello two\r\n");
    t.f.write("A.txt", "HELLO a\n");
    t.f.write("sub/c.txt", "say hello\n");
    let hits = matches(&t.search(&json!({ "pattern": "hello", "glob": "*.txt" })));
    assert_eq!(
        hits,
        [
            "A.txt:1: HELLO a",
            "b.txt:1: Hello one",
            "b.txt:3: hello two",
            "sub/c.txt:1: say hello"
        ]
    );
    let exact =
        matches(&t.search(&json!({ "pattern": "hello", "caseSensitive": true, "glob": "*.txt" })));
    assert_eq!(exact, ["b.txt:3: hello two", "sub/c.txt:1: say hello"]);
}

/// T-P1.4-103: `maxMatches`, the 500-character cut and the token cap.
#[test]
fn t103_caps() {
    let root = Root::new("t103");
    let many: String = (1..=1500).fold(String::new(), |mut acc, n| {
        acc.push_str(&format!("match {n}\n"));
        acc
    });
    root.write("s/many.txt", many);
    root.write("t/long.txt", format!("{}\n", "m".repeat(2000)));
    let wide: String = (0..1000)
        .map(|_| format!("{}\n", "w".repeat(600)))
        .collect();
    root.write("u/wide.txt", wide);
    let home = Root::new("t103-home");
    let run = |folder: &str, args: serde_json::Value| {
        let ctx = context(&root.path.join(folder), &home.path, None);
        svapna_agent::tools::run(&ctx, "search", &obj(&args))
    };
    let d = run("s", json!({ "pattern": "match" }));
    assert_eq!(matches(&d).len(), 200);
    assert!(
        d.model_text.contains("stopped at maxMatches = 200"),
        "{}",
        d.model_text
    );
    assert_eq!(
        matches(&run("s", json!({ "pattern": "match", "maxMatches": 1000 }))).len(),
        1000
    );
    let long = run("t", json!({ "pattern": "m" }));
    assert_eq!(
        matches(&long),
        [format!("long.txt:1: {} …", "m".repeat(500))]
    );
    let w = run("u", json!({ "pattern": "w", "maxMatches": 1000 }));
    assert!(w.model_text.len().div_ceil(3) <= 20_000);
    assert!(
        w.model_text.contains("output capped at 20,000 tokens"),
        "{}",
        &w.model_text[w.model_text.len() - 300..]
    );
}

/// T-P1.4-104 (H27): files over 10 MiB and binary files are skipped and
/// counted; exactly 10 MiB is searched.
#[test]
fn t104_skips() {
    let t = T::new("t104");
    let mib10 = 10 * 1024 * 1024;
    let mut exact = b"NEEDLE-104\n".to_vec();
    exact.resize(mib10, b'.');
    t.f.write("exact.txt", &exact);
    let mut over = b"NEEDLE-104\n".to_vec();
    over.resize(mib10 + 1, b'.');
    t.f.write("over.txt", &over);
    t.f.write("bin.dat", b"NEEDLE-104\n\x00\x01");
    let s = t.search(&json!({ "pattern": "NEEDLE-104" }));
    assert_eq!(matches(&s), ["exact.txt:1: NEEDLE-104"]);
    assert!(
        s.model_text.contains("1 binary file") && s.model_text.contains("1 file over 10 MB"),
        "{}",
        s.model_text
    );
}

/// T-P1.4-105: `path`, `glob` and ignore rules narrow a search.
#[test]
fn t105_path_glob() {
    let t = T::new("t105");
    t.f.write("docs/x.MD", "zz-105\n");
    t.f.write("src/x.rs", "zz-105\n");
    assert_eq!(
        matches(&t.search(&json!({ "pattern": "zz-105", "path": "src" }))),
        ["src/x.rs:1: zz-105"]
    );
    assert_eq!(
        matches(&t.search(&json!({ "pattern": "zz-105", "glob": "*.md" }))),
        ["docs/x.MD:1: zz-105"]
    );
    assert_eq!(
        matches(&t.search(&json!({ "pattern": "zz-105", "path": "src/x.rs" }))),
        ["src/x.rs:1: zz-105"]
    );
}

/// T-P1.4-106 (H28): an invalid regex is a tool error.
#[test]
fn t106_invalid_regex() {
    let t = T::new("t106");
    for p in ["(", "[a-", r"\p{Nope}", "a{1000}{1000}{1000}"] {
        let run = t.search(&json!({ "pattern": p }));
        assert!(
            !run.ok && run.model_text.starts_with("invalid pattern"),
            "{p}: {}",
            run.model_text
        );
    }
}
