//! Perf PR 2C Z6.1 and Z6.3 (T-PERF-71, 72, 78, 79): `search`, `list` and `read_file` give main's output; the size check uses the opened handle; the relative path is built only for a file with a match.

use std::os::windows::fs::MetadataExt as _;
use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::tools::ToolRun;

use crate::gold;
use crate::perf_fsinfo::set_attributes;
use crate::support::T;

const MIB: usize = 1024 * 1024;

/// A run as a digest value, the root's path replaced.
fn digest(run: &ToolRun, root: &Path) -> Value {
    let clean = |s: &str| {
        let r = root.display().to_string();
        s.replace(&r, "<ROOT>")
            .replace(&r.replace('\\', "/"), "<ROOT>")
    };
    json!({
        "ok": run.ok,
        "model": clean(&run.model_text),
        "full": clean(&run.full_text),
        "display": clean(&run.display),
    })
}

/// Text of exactly `len` bytes whose first line is `needle`, lines of 100 bytes after it.
fn padded(len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(b"needle\n");
    while out.len() < len {
        out.push(if (out.len() + 1) % 100 == 0 {
            b'\n'
        } else {
            b'x'
        });
    }
    out.truncate(len);
    out
}

/// T-PERF-71: H27's 10 MiB limit (10 x 2^20) on the size the opened handle reports.
#[test]
fn perf71_size_limit_from_the_handle() {
    let t = T::new("perf71");
    let sizes = [
        ("s1", 7),
        ("s2", 10 * MIB - 1),
        ("s3", 10 * MIB),
        ("s4", 10 * MIB + 1),
        ("s5", 10 * MIB + 1024),
    ];
    for (name, len) in sizes {
        t.f.write(&format!("big/{name}.txt"), padded(len));
    }
    t.f.write("big/small.txt", "no term here\n");
    let run = t.search(&json!({ "pattern": "needle", "path": "big" }));
    assert!(run.ok, "{}", run.model_text);
    let text = &run.model_text;
    for hit in ["s1.txt", "s2.txt", "s3.txt"] {
        assert!(
            text.contains(&format!("big/{hit}:1: needle")),
            "{hit}: {text}"
        );
    }
    for skipped in ["s4.txt", "s5.txt"] {
        assert!(!text.contains(skipped), "{skipped} was searched: {text}");
    }
    let read = t.read("big/s4.txt");
    let list = t.list(&json!({ "path": "big" }));
    gold::same(
        "71-size-limit",
        &json!({
            "search": digest(&run, &t.f.repo),
            "list": digest(&list, &t.f.repo),
            "read-s4": digest(&read, &t.f.repo),
        }),
    );
}

/// T-PERF-72: every skip reason of `search`, `list` and `read_file` equals main's.
#[test]
fn perf72_skip_reasons_equal_main() {
    let mut t = T::new("perf72");
    let term = "needle in this file\n";
    for rel in [
        "plain.txt",
        ".env",
        "keys.pem",
        "folder.pem/inside.txt",
        "h1.txt",
        "binary.bin",
        "invalid-utf8.txt",
        "inner/ok.txt",
    ] {
        t.f.write(rel, term);
    }
    t.f.write("binary.bin", b"needle\0\0\x01\x02");
    t.f.write("invalid-utf8.txt", b"needle \xff\xfe broken\n");
    let utf16: Vec<u8> = [0xFFFEu16]
        .into_iter()
        .chain("needle utf16\n".encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    t.f.write("utf16-bom.txt", &utf16);
    let no_bom: Vec<u8> = "needle utf16\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    t.f.write("utf16-nobom.txt", &no_bom);
    std::fs::hard_link(t.f.at("h1.txt"), t.f.at("h2.txt")).expect("hard link inside");
    std::fs::hard_link(t.f.root.path.join("outside.txt"), t.f.at("hl-out.txt"))
        .expect("hard link to outside");
    t.f.write("offline.txt", term);
    let offline = set_attributes(&t.f.at("offline.txt"), 0x1000);
    t.f.write("big.txt", padded(10 * MIB + 1));
    let mut long = String::new();
    for i in 0..5 {
        long.push_str(&format!("a-folder-name-of-forty-characters-{i:04}/"));
    }
    t.f.write(&format!("{long}deep.txt"), term);
    let outside = t.f.root.path.join("repo-x").display().to_string();
    let inside = t.f.at("inner").display().to_string();
    t.f.root.junction("repo/jout", &outside);
    t.f.root.junction("repo/jin", &inside);
    t.f.root
        .junction("repo/junc-unc", r"\\localhost\C$\Windows");
    let symlink = t.f.root.symlink_file(
        "repo/slink.txt",
        &format!("{}\\outside.txt", t.f.root.path.display()),
    );
    if !symlink || !offline {
        eprintln!("SKIPPED T-PERF-72 rows: symlink {symlink}, offline {offline}");
    }
    t.refresh(None);
    let root = t.f.repo.clone();
    let mut out = serde_json::Map::new();
    out.insert(
        "search".into(),
        digest(&t.search(&json!({ "pattern": "needle" })), &root),
    );
    out.insert("list".into(), digest(&t.list(&json!({})), &root));
    out.insert(
        "list-recursive".into(),
        digest(&t.list(&json!({ "glob": "**/*" })), &root),
    );
    let mut names = vec![
        "plain.txt",
        ".env",
        "keys.pem",
        "folder.pem/inside.txt",
        "h1.txt",
        "h2.txt",
        "hl-out.txt",
        "binary.bin",
        "invalid-utf8.txt",
        "utf16-bom.txt",
        "utf16-nobom.txt",
        "offline.txt",
        "big.txt",
        "jout/secret.txt",
        "jin/ok.txt",
        "junc-unc/win.ini",
        "slink.txt",
    ];
    let deep = format!("{long}deep.txt");
    names.push(&deep);
    for name in names {
        out.insert(format!("read:{name}"), digest(&t.read(name), &root));
    }
    gold::same("72-skip-reasons", &Value::Object(out));
    let _ = std::fs::metadata(&root).map(|m| m.file_attributes());
}

/// The tree T-PERF-78 and 79 search: 200 files over folders, with the shapes the rows need.
fn tree78() -> T {
    let t = T::new("perf78");
    for i in 0..200 {
        let folder = i % 10;
        let body = if i % 4 == 0 {
            format!("first\nhit number {i}\nlast {i}\n")
        } else {
            format!("first\nnothing {i}\nlast\n")
        };
        t.f.write(&format!("t/d{folder}/f{i:03}.txt"), body);
    }
    t.f.write("t/edge.txt", "hit first\nmiddle\nhit last");
    t.f.write("t/deep/a/b/c/d/e/f/g/h/deep.txt", "hit deep\n");
    t.f.write("t/ünï/日本語/émoji-😀.txt", "hit unicode\n");
    t.f.write("t/Case/Same.txt", "hit upper\n");
    t.f.write("t/case/same.txt", "hit lower\n");
    t.f.write("t/crlf.txt", b"foo\r\nbar\r\nfoo\r\n");
    t.f.write("t/keys.pem/hit.txt", "hit in secret folder\n");
    t.f.write("t/binary.bin", b"hit\0binary");
    t.f.write("t/bigskip.txt", padded(10 * MIB + 1));
    t.f.write(
        "t/many.txt",
        (1..=300)
            .map(|n| format!("hit line {n}\n"))
            .collect::<String>(),
    );
    let mut long = String::new();
    for i in 0..5 {
        long.push_str(&format!("long-name-folder-of-forty-characters-{i:03}/"));
    }
    t.f.write(&format!("t/{long}x.txt"), "hit long path\n");
    t
}

/// The searches of T-PERF-78: name and arguments.
fn searches() -> Vec<(&'static str, Value)> {
    vec![
        ("a-no-match", json!({ "pattern": "zzz-not-there" })),
        ("b-fifty-files", json!({ "pattern": "hit number" })),
        (
            "c-line1-and-last",
            json!({ "pattern": "hit", "glob": "edge.txt" }),
        ),
        ("d-deep", json!({ "pattern": "hit deep" })),
        ("e-unicode", json!({ "pattern": "unicode" })),
        ("g-case-names", json!({ "pattern": "hit (upper|lower)" })),
        (
            "h-glob-nothing",
            json!({ "pattern": "hit", "glob": "*.nothing" }),
        ),
        (
            "i-glob-half",
            json!({ "pattern": "hit", "glob": "d[0-4]/**/*.txt" }),
        ),
        ("j-max1", json!({ "pattern": "hit", "maxMatches": 1 })),
        ("j-max200", json!({ "pattern": "hit", "maxMatches": 200 })),
        (
            "j-exact",
            json!({ "pattern": "hit number", "maxMatches": 50 }),
        ),
        (
            "k-anchored-crlf",
            json!({ "pattern": "^foo$", "glob": "crlf.txt" }),
        ),
        ("l-skipped-only", json!({ "pattern": "binary" })),
        ("m-secret-folder", json!({ "pattern": "secret folder" })),
        ("long-path", json!({ "pattern": "long path" })),
        (
            "case-sensitive",
            json!({ "pattern": "Hit", "caseSensitive": true }),
        ),
        ("default", json!({ "pattern": "hit" })),
    ]
}

/// T-PERF-78: the output text, order, counts and notes equal main's.
#[test]
fn perf78_search_output_equals_main() {
    let t = tree78();
    let mut out = serde_json::Map::new();
    for (name, args) in searches() {
        let mut args = args;
        if args.get("path").is_none() {
            args["path"] = json!("t");
        }
        out.insert(name.to_owned(), digest(&t.search(&args), &t.f.repo));
    }
    gold::same("78-search-output", &Value::Object(out));
}

/// T-PERF-79: the relative path is built only for a file with a match.
#[cfg(feature = "test-support")]
#[test]
fn perf79_relative_path_only_on_match() {
    let t = tree78();
    let _ = svapna_agent::seams::take_relative_paths();
    let run = |args: Value| {
        let run = t.search(&args);
        assert!(run.ok, "{}", run.model_text);
        (run, svapna_agent::seams::take_relative_paths())
    };
    let (_, none) = run(json!({ "pattern": "zzz-not-there", "path": "t" }));
    assert_eq!(none, 0, "a search with no match built paths");
    let (_, glob) = run(json!({ "pattern": "hit", "glob": "*.nothing", "path": "t" }));
    assert_eq!(glob, 0);
    let (_, fifty) = run(json!({ "pattern": "hit number", "path": "t" }));
    assert_eq!(fifty, 50, "one path per file with a match");
    let (_, one) = run(json!({ "pattern": "hit", "maxMatches": 1, "path": "t" }));
    assert_eq!(one, 1);
    let (_, skipped) = run(json!({ "pattern": "binary", "path": "t" }));
    assert_eq!(skipped, 0, "a skipped file built a path");
    let (two, built) = run(json!({ "pattern": "hit", "glob": "edge.txt" }));
    assert_eq!(
        built, 1,
        "two matches in one file build one path: {}",
        two.model_text
    );
}
