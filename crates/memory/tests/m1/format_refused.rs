//! What a node file may not hold, and the edges of what it may (T-M1-39 to 47, 49 to 52, 54).

use svapna_memory::{Author, Kind, MemoryError, MemoryPath, NodeFile, ScopeKind};

use crate::nodes::*;

/// Each row: the key whose line is replaced, the new line, and the line svapna writes for the same values when it can read them.
type Row<'a> = (&'a str, &'a str, Option<&'a str>);

/// Every row is refused, and an offset is the first byte that differs from the canonical file.
fn refused_lines(gold: &str, path: &MemoryPath, rows: &[Row<'_>]) {
    for (key, line, canonical) in rows {
        let bad = with_line(gold, key, &format!("{line}\n"));
        let at = canonical.map(|canonical| {
            let ours = with_line(gold, key, &format!("{canonical}\n"));
            first_difference(bad.as_bytes(), ours.as_bytes()).expect("they differ")
        });
        assert_refused_at(line, path, bad.as_bytes(), at);
    }
}

fn accepted_lines(gold: &str, path: &MemoryPath, rows: &[(&str, &str)]) {
    for (key, line) in rows {
        let file = with_line(gold, key, &format!("{line}\n"));
        assert_round_trip(line, path, file.as_bytes());
    }
}

/// N-MIN with this raw text after its title's `NODE`.
fn in_title(raw: &[u8]) -> (Vec<u8>, usize) {
    let at = N_MIN.find("NODE").expect("the title") + 4;
    let bytes = N_MIN.as_bytes();
    ([&bytes[..at], raw, &bytes[at..]].concat(), at)
}

#[test]
fn t39_encoding() {
    let path = n_min_path();
    let bom = format!("\u{feff}{N_MIN}");
    assert_refused_at("a BOM", &path, bom.as_bytes(), None);
    let crlf = N_MIN.replace('\n', "\r\n");
    assert_refused_at("CRLF", &path, crlf.as_bytes(), None);
    let body = format!("{N_MIN}one\rtwo\n");
    assert_refused_at("a CR in the body", &path, body.as_bytes(), None);
    for (what, raw) in [
        ("a lone 0xFF", &b"\xff"[..]),
        ("an overlong slash", b"\xc0\xaf"),
        ("an encoded surrogate", b"\xed\xa0\x80"),
    ] {
        assert_refused_at(what, &path, &in_title(raw).0, None);
        let body = [N_MIN.as_bytes(), raw, b"\n"].concat();
        assert_refused_at(what, &path, &body, None);
    }
    for (what, raw) in [
        ("a CR in a string", "\r"),
        ("U+0001", "\u{1}"),
        ("a tab", "\t"),
        ("U+007F", "\u{7f}"),
        ("U+0085", "\u{85}"),
    ] {
        let (bytes, at) = in_title(raw.as_bytes());
        assert_refused_at(what, &path, &bytes, Some(at));
    }
    let nul = format!("{N_MIN}one\0two\tthree\n");
    assert_round_trip("a NUL and a tab in the body", &path, nul.as_bytes());
}

fn newer(what: &str, path: &MemoryPath, bytes: &str) {
    match parse_any(path, bytes.as_bytes()) {
        Err(MemoryError::NewerFormat { path: p }) => assert_eq!(p, path.as_str(), "{what}"),
        other => panic!("{what}: expected newerFormat, got {other:?}"),
    }
}

#[test]
fn t40_a_newer_version_after_a_blank_line() {
    let file = with_line(N_MIN, "v", "v = 3\n");
    newer("a blank line first", &n_min_path(), &format!("\n{file}"));
}

#[test]
fn t40_the_version_is_read_first() {
    let node = n_min_path();
    let stone = ts_1_path();
    let v = |line: &str| with_line(N_MIN, "v", line);
    let mixed = format!("\u{feff}{}", v("v = 3\r\nfoo = 1\n"));
    newer("with a BOM, a CR and an unknown key", &node, &mixed);
    let third = with_line(&v(""), "title", "v = 3\ntitle = \"x\"\n");
    newer("on a later line", &node, &third);
    newer("a tombstone", &stone, &with_line(TS_1, "v", "v = 3\n"));
    newer("twenty digits", &node, &v("v = 99999999999999999999\n"));
    newer("beside v = 1", &node, &v("v = 1\nv = 3\n"));
    newer(
        "beside a string with no end",
        &node,
        &v("v = 3\nfoo = \"\u{1}\n"),
    );
    newer("no closing line", &node, "+++\nv = 3\n");

    for line in [
        "v = 0",
        "v = -1",
        "v = \"1\"",
        "v = 1.0",
        "v = 01",
        "v = +1",
        "",
    ] {
        let lines = format!("{line}{}", if line.is_empty() { "" } else { "\n" });
        assert_refused(line, &node, v(&lines).as_bytes());
        let file = with_line(TS_1, "v", &lines);
        assert_refused(line, &stone, file.as_bytes());
    }
    let second = with_line(&v(""), "id", "id = \"p8d2r7wc\"\nv = 1\n");
    assert_refused("v on the second line", &node, second.as_bytes());
    let second = with_line(
        &with_line(TS_1, "v", ""),
        "id",
        "id = \"t5v6w7y8\"\nv = 1\n",
    );
    assert_refused(
        "a tombstone's v on the second line",
        &stone,
        second.as_bytes(),
    );
    let body = format!("{N_MIN}v = 2\n");
    assert_round_trip("v = 2 in the body", &node, body.as_bytes());
}

#[test]
fn t41_the_header_s_shape() {
    let path = n_min_path();
    let open = N_MIN.strip_prefix("+++\n").expect("the opening line");
    let inner = open.strip_suffix("+++\n").expect("the closing line");
    for (what, file) in [
        ("nothing at all", String::new()),
        ("no opening line", open.to_owned()),
        ("no closing line", format!("+++\n{inner}")),
        ("a space after the opening line", format!("+++ \n{open}")),
        (
            "a space after the closing line",
            format!("+++\n{inner}+++ \n"),
        ),
        ("four plus signs", format!("++++\n{open}")),
        ("four plus signs at the end", format!("+++\n{inner}++++\n")),
        ("a blank line first", format!("\n{N_MIN}")),
        ("no LF at the end", format!("+++\n{inner}+++")),
        ("only the two lines", "+++\n+++\n".to_owned()),
    ] {
        assert_refused_at(what, &path, file.as_bytes(), None);
    }
    assert_round_trip("an empty body", &path, N_MIN.as_bytes());
}

#[test]
fn t42_keys() {
    let path = n_min_path();
    for key in [
        "v",
        "id",
        "title",
        "kind",
        "scope",
        "summary",
        "openWhen",
        "links",
        "codeRefs",
        "pinned",
        "protected",
        "immune",
        "author",
        "created",
        "updated",
    ] {
        let file = with_line(N_MIN, key, "");
        assert_refused_at(key, &path, file.as_bytes(), None);
    }
    let title = "title = \"NODE-TEXT-10\"\n";
    let twice = format!("{title}{title}");
    for (what, file) in [
        ("an unknown key", format!("{title}foo = \"x\"\n")),
        ("a key twice", twice),
    ] {
        let file = with_line(N_MIN, "title", &file);
        assert_refused_at(what, &path, file.as_bytes(), None);
    }
    for (key, snake) in [("openWhen", "open_when"), ("codeRefs", "code_refs")] {
        let file = N_MIN.replace(key, snake);
        assert_refused_at(snake, &path, file.as_bytes(), None);
    }
    let id = "id = \"p8d2r7wc\"\n";
    let swapped = N_MIN.replace(&format!("{id}{title}"), &format!("{title}{id}"));
    let at = first_difference(swapped.as_bytes(), N_MIN.as_bytes());
    assert_eq!(at, N_MIN.find("id = "));
    assert_refused_at("two keys swapped", &path, swapped.as_bytes(), at);
}

#[test]
fn t43_layout_inside_the_header() {
    let path = n_full_path();
    for (what, from, to) in [
        ("a blank line", "kind = ", "\nkind = "),
        (
            "a blank line before the evidence",
            "[[evidence]]\ndate = \"2026-12-16\"",
            "\n[[evidence]]\ndate = \"2026-12-16\"",
        ),
        (
            "a blank line between two evidence tables",
            "[[evidence]]\ndate = \"2026-12-17\"",
            "\n[[evidence]]\ndate = \"2026-12-17\"",
        ),
        ("a comment", "kind = ", "# comment\nkind = "),
        ("spaces after a value", "pinned = true", "pinned = true  "),
        ("no spaces", "title = ", "title="),
        ("two spaces", "title = ", "title  = "),
        ("a tab", "title = ", "title\t=\t"),
    ] {
        let file = N_FULL.replacen(from, to, 1);
        let at = first_difference(file.as_bytes(), N_FULL.as_bytes());
        assert!(at.is_some(), "{what}: nothing changed");
        assert_refused_at(what, &path, file.as_bytes(), at);
    }
}

#[test]
fn t44_values() {
    let path = n_min_path();
    refused_lines(
        N_MIN,
        &path,
        &[
            ("title", "title = 'x'", None),
            ("title", "title = \"\"\"x\"\"\"", None),
            ("title", "title = \"x", None),
            ("title", "title = \"\\x\"", None),
            ("title", "title = \"\\ud800\"", None),
            ("title", "title = \"\\t\"", Some("title = \"\\u0009\"")),
            ("title", "title = \"\\n\"", Some("title = \"\\u000A\"")),
            ("title", "title = \"\\u001f\"", Some("title = \"\\u001F\"")),
            (
                "title",
                "title = \"\\U0000001F\"",
                Some("title = \"\\u001F\""),
            ),
            ("title", "title = \"\\u0041\"", Some("title = \"A\"")),
            ("links", "links = [ ]", Some("links = []")),
            ("pinned", "pinned = True", None),
            ("pinned", "pinned = \"false\"", None),
            ("created", "created = 2026-12-18T10:00:00Z", None),
            ("created", "created = \"2026-12-18T10:00:00.5Z\"", None),
            ("created", "created = \"2026-12-18T10:00:00+00:00\"", None),
            ("created", "created = \"2026-12-18 10:00:00Z\"", None),
            ("created", "created = \"2026-12-18T10:00Z\"", None),
            ("created", "created = \"2026-02-30T10:00:00Z\"", None),
            ("created", "created = \"2026-12-31T23:59:60Z\"", None),
            ("created", "created = \"2026-12-18T24:00:00Z\"", None),
            ("updated", "updated = \"2025-02-29T10:00:00Z\"", None),
            ("updated", "updated = \"2026-13-01T10:00:00Z\"", None),
            ("updated", "updated = \"2026-12-18T10:00:00z\"", None),
        ],
    );
    let link = "{ to = \"zzzzzzzz\", rel = \"open\" }";
    let one = format!("links = [{link}]");
    let two = format!("links = [{link}, {link}]");
    let tight = "links = [{to = \"zzzzzzzz\",rel = \"open\"}]";
    let no_space = format!("links = [{link},{link}]");
    let trailing = format!("links = [{link},]");
    refused_lines(
        N_MIN,
        &path,
        &[
            ("links", tight, Some(&one)),
            ("links", &no_space, Some(&two)),
            ("links", &trailing, Some(&one)),
        ],
    );
    accepted_lines(
        N_MIN,
        &path,
        &[
            ("created", "created = \"2028-02-29T10:00:00Z\""),
            ("title", "title = \"\""),
            (
                "title",
                "title = \"\\\" \\\\ \\u0000 \\u001F \\u007F \\u0085\"",
            ),
            (
                "title",
                "title = \"\u{2028} \u{202e} \u{200d} \u{1f600} \u{10ffff}\"",
            ),
            ("links", &two),
        ],
    );
}

#[test]
fn t45_closed_values() {
    let path = n_min_path();
    let link = |rel: &str| format!("links = [{{ to = \"zzzzzzzz\", rel = \"{rel}\" }}]");
    let supersedes = link("supersedes");
    refused_lines(
        N_MIN,
        &path,
        &[
            ("kind", "kind = \"behavior\"", None),
            ("kind", "kind = \"aiFailure\"", None),
            ("kind", "kind = \"Index\"", None),
            ("kind", "kind = \"\"", None),
            ("scope", "scope = \"global\"", None),
            ("author", "author = \"agent\"", None),
            ("links", &supersedes, None),
            (
                "links",
                "links = [{ to = \"zzzzzzzz\", rel = \"open\", why = \"x\" }]",
                None,
            ),
            ("links", "links = [{ to = \"zzzzzzzz\" }]", None),
            (
                "links",
                "links = [{ rel = \"open\", to = \"p8d2r7wc\" }]",
                Some("links = [{ to = \"p8d2r7wc\", rel = \"open\" }]"),
            ),
        ],
    );
    let (open, conflicts) = (link("open"), link("conflicts"));
    accepted_lines(
        N_MIN,
        &path,
        &[
            ("kind", "kind = \"index\""),
            ("kind", "kind = \"userPreference\""),
            ("kind", "kind = \"projectConvention\""),
            ("kind", "kind = \"projectPointer\""),
            ("scope", "scope = \"user\""),
            ("scope", "scope = \"project\""),
            ("links", &open),
            ("links", &conflicts),
            ("links", "links = [{ to = \"root\", rel = \"open\" }]"),
        ],
    );
}

#[test]
fn t46_keys_that_depend_on_the_author() {
    let user = n_min_path();
    let author = "author = \"user\"";
    refused_lines(
        N_MIN,
        &user,
        &[
            ("author", &format!("{author}\nmodel = \"m\""), None),
            ("author", &format!("{author}\ndreamLogic = \"1\""), None),
        ],
    );
    let dream = n_dream_path();
    for key in ["model", "dreamLogic"] {
        let file = with_line(N_DREAM, key, "");
        assert_refused_at(key, &dream, file.as_bytes(), None);
    }
    let bare = NodeFile {
        evidence: Vec::new(),
        ..n_dream()
    };
    let bytes = bare.to_bytes(&dream).expect("written");
    assert_round_trip("a dream node with no evidence", &dream, &bytes);
    assert_round_trip("a user node with no evidence", &user, N_MIN.as_bytes());
}

#[test]
fn t47_ids_and_the_root_rule() {
    let named = |id: &str| with_line(N_MIN, "id", &format!("id = \"{id}\"\n"));
    for id in ["k3m9q2xa", "00000000", "zzzzzzzz"] {
        let at = path(&format!("user/nodes/{id}.md"));
        assert_round_trip(id, &at, named(id).as_bytes());
    }
    let at = n_min_path();
    for id in [
        "k3m9q2xi",
        "k3m9q2xl",
        "k3m9q2xo",
        "k3m9q2xu",
        "K3M9Q2XA",
        "k3m9q2x",
        "k3m9q2xaa",
        "k3m9q2x\u{430}",
        "",
        "Root",
    ] {
        assert_refused_at(id, &at, named(id).as_bytes(), None);
    }
    for id in ["root", "k3m9q2xa"] {
        assert_refused_at(id, &at, named(id).as_bytes(), None);
    }
    let root = path("user/root.md");
    let other = with_line(ROOT_USER, "id", "id = \"k3m9q2xa\"\n");
    assert_refused_at("a root with a node's id", &root, other.as_bytes(), None);
    let stone = path("user/tombstones/k3m9q2xa.toml");
    let other = with_line(TS_1, "id", "id = \"p8d2r7wc\"\n");
    assert_refused_at(
        "a tombstone with another id",
        &stone,
        other.as_bytes(),
        None,
    );
}

#[test]
fn t49_evidence() {
    let path = n_dream_path();
    let with = |key: &str, value: &str| format!("{key} = \"{value}\"");
    let mut bad = vec![
        ("hash", with("hash", &H1[..63])),
        ("hash", with("hash", &format!("{H1}1"))),
        ("hash", with("hash", &H2.to_uppercase())),
        ("hash", with("hash", &format!("g{}", &H1[1..]))),
        ("source", with("source", "userSaid")),
        ("project", with("project", "not-a-uuid")),
        ("project", with("project", &PA.to_uppercase())),
        ("date", with("date", "2026-12-17T00:00:00Z")),
        ("date", with("date", "2026-02-30")),
        ("date", with("date", "2025-02-29")),
        ("date", with("date", "2026-1-02")),
        ("snippet", "snippet = 1".to_owned()),
        ("snippet", with("snippet", "x") + "\nfoo = \"x\""),
    ];
    for key in ["date", "hash", "source", "project"] {
        bad.push((key, String::new()));
    }
    for (key, line) in &bad {
        refused_lines(N_DREAM, &path, &[(key, line, None)]);
    }
    let none = with_line(N_DREAM, "snippet", "");
    assert_refused_at("no snippet", &path, none.as_bytes(), None);
    let other = N_DREAM.replace("[[evidence]]", "[[proof]]");
    assert_refused_at("another table", &path, other.as_bytes(), None);

    let hash = format!("hash = \"{H1}\"\n");
    let source = "source = \"repo\"\n";
    let swapped = N_DREAM.replace(&format!("{hash}{source}"), &format!("{source}{hash}"));
    let at = N_DREAM.find("hash = ");
    assert_refused_at("keys out of order", &path, swapped.as_bytes(), at);

    let good: Vec<String> = ["userTyped", "userPasted", "repo", "toolOutput"]
        .iter()
        .map(|s| with("source", s))
        .collect();
    for line in &good {
        accepted_lines(N_DREAM, &path, &[("source", line)]);
    }
    let leap = with("date", "2028-02-29");
    accepted_lines(N_DREAM, &path, &[("date", &leap)]);
    assert_round_trip("two items", &n_full_path(), N_FULL.as_bytes());
}

#[test]
fn t50_code_refs() {
    let path = n_min_path();
    let refs = |fields: &str| format!("codeRefs = [{{ {fields} }}]");
    let long = format!("path = \"a\", commit = \"{H1}\"");
    let good = [
        "path = \"a/b.rs\", symbol = \"f\", branch = \"main\", commit = \"0123abc\"",
        "path = \"a\", branch = \"main\", commit = \"0123456789abcdef0123456789abcdef01234567\"",
        "path = \"a\", symbol = \"f\", commit = \"0123abc\"",
        "path = \"../../a\", commit = \"0123abc\"",
        long.as_str(),
    ];
    for fields in good {
        accepted_lines(N_MIN, &path, &[("codeRefs", &refs(fields))]);
    }
    for (fields, canonical) in [
        (
            "commit = \"1\", path = \"a\"",
            Some("path = \"a\", commit = \"1\""),
        ),
        (
            "path = \"a\", branch = \"b\", symbol = \"f\", commit = \"1\"",
            Some("path = \"a\", symbol = \"f\", branch = \"b\", commit = \"1\""),
        ),
        ("path = \"a\", branch = 1, commit = \"1\"", None),
        ("path = \"a\", commit = \"1\", line = \"4\"", None),
        ("path = \"a\", commit = \"1\", commit = \"1\"", None),
        ("path = \"a\"", None),
        ("commit = \"1\"", None),
    ] {
        let canonical = canonical.map(refs);
        let row = ("codeRefs", &*refs(fields), canonical.as_deref());
        refused_lines(N_MIN, &path, &[row]);
    }
}

#[test]
fn t51_flags() {
    let path = n_min_path();
    for key in ["pinned", "protected", "immune"] {
        for value in ["true", "false"] {
            accepted_lines(N_MIN, &path, &[(key, &format!("{key} = {value}"))]);
        }
        for value in ["\"false\"", "0", "1", "[]"] {
            refused_lines(N_MIN, &path, &[(key, &format!("{key} = {value}"), None)]);
        }
    }
    let immune = with_line(N_MIN, "immune", "immune = true\n");
    let node = NodeFile::parse(&path, immune.as_bytes()).expect("parses");
    assert!(node.immune && !node.pinned && !node.protected);
}

#[test]
fn t52_the_body() {
    let path = n_min_path();
    let written = |body: &str| {
        NodeFile {
            body: body.to_owned(),
            ..n_min()
        }
        .to_bytes(&path)
    };
    for body in [
        "",
        "one line\n",
        "one\n+++\ntwo\n",
        "one\n\ntwo\n",
        "+++ \n",
        "++++\n",
    ] {
        let file = format!("{N_MIN}{body}");
        assert_round_trip(body, &path, file.as_bytes());
        assert_eq!(written(body).expect("written"), file.into_bytes());
    }
    for body in [
        "one\n\n",
        "\n\n",
        "one",
        "+++\none\n",
        "+++\n",
        "one\r\n",
        "one\rtwo\n",
    ] {
        let file = format!("{N_MIN}{body}");
        assert_refused(body, &path, file.as_bytes());
        match written(body) {
            Err(MemoryError::NotCanonical { path: p, .. }) => assert_eq!(p, path.as_str()),
            other => panic!("{body:?} was written: {other:?}"),
        }
    }
}

#[test]
fn t54_roots() {
    let user = path("user/root.md");
    let project = path(&format!("projects/{PA}/root.md"));
    assert_round_trip("the user's root", &user, ROOT_USER.as_bytes());
    assert_round_trip("a project's root", &project, ROOT_PROJECT.as_bytes());
    accepted_lines(
        ROOT_USER,
        &user,
        &[
            (
                "links",
                "links = [{ to = \"zzzzzzzz\", rel = \"open\" }, { to = \"p8d2r7wc\", rel = \"conflicts\" }]",
            ),
            ("updated", "updated = \"2026-12-19T10:00:00Z\""),
        ],
    );
    refused_lines(
        ROOT_USER,
        &user,
        &[
            ("protected", "protected = true", None),
            ("pinned", "pinned = true", None),
            ("immune", "immune = true", None),
            ("kind", "kind = \"projectConvention\"", None),
            ("scope", "scope = \"project\"", None),
            ("title", "title = \"Notes\"", None),
            ("title", "title = \"Project memory\"", None),
            ("summary", "summary = \"Other.\"", None),
            ("openWhen", "openWhen = \"Sometimes.\"", None),
            (
                "codeRefs",
                "codeRefs = [{ path = \"a\", commit = \"1\" }]",
                None,
            ),
            (
                "author",
                "author = \"dream\"\nmodel = \"m\"\ndreamLogic = \"1\"",
                None,
            ),
        ],
    );
    let body = format!("{ROOT_USER}text\n");
    assert_refused_at("a body", &user, body.as_bytes(), None);
    let evidence = &N_DREAM[N_DREAM.find("[[evidence]]").expect("evidence")..];
    let evidence = evidence.strip_suffix("NODE-TEXT-17\n").expect("the body");
    let head = ROOT_USER.strip_suffix("+++\n").expect("the closing line");
    let file = format!("{head}{evidence}");
    assert_refused_at("evidence", &user, file.as_bytes(), None);
    for (what, file, at) in [
        ("a project's root for the user", ROOT_PROJECT, &user),
        ("the user's root for a project", ROOT_USER, &project),
    ] {
        assert_refused_at(what, at, file.as_bytes(), None);
    }
    let root = NodeFile::parse(&user, ROOT_USER.as_bytes()).expect("a root");
    assert_eq!(
        (root.kind, root.scope, &root.author, root.immune),
        (Kind::Index, ScopeKind::User, &Author::User, false)
    );
    let pinned = NodeFile {
        pinned: true,
        ..root
    };
    assert!(matches!(
        pinned.to_bytes(&user),
        Err(MemoryError::NotCanonical { .. })
    ));
}
