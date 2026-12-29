//! Reading the file (C2 to C7): T-O1-05, 07, 08, 10 to 20, 26, 27, 86 and 93.

use svapna_protocol::{
    ChatMode, ConfigChangeKind, ConfigProblemKind as K, Escalation, ProjectConfig,
    ProjectConfigState as S, ReviewLevel,
};

use crate::h::*;

const LISTS: [&str; 4] = ["testFiles", "checkConfig", "criticalPaths", "copyIgnored"];

/// A file with one test whose `attribute` is the TOML `value`.
fn one_test(attribute: &str, value: &str) -> String {
    let mut t = format!("v = 1\n[[test]]\n{attribute} = {value}\n");
    for (key, usual) in [("name", "\"n\""), ("command", "\"c\"")] {
        if key != attribute {
            t.push_str(&format!("{key} = {usual}\n"));
        }
    }
    t
}

/// Rows of a text and the field refused, `None` when it reads; every failing row is listed.
struct Rows<'a>(&'a B, Vec<String>);

impl<'a> Rows<'a> {
    fn new(b: &'a B) -> Self {
        Self(b, Vec::new())
    }

    fn row(&mut self, text: &str, field: Option<&str>) {
        let got = self.0.parse(text);
        let ok = match (&got, field) {
            (Ok(_), None) => true,
            (Err(p), Some(f)) => *p == problem(K::InvalidValue, Some(f)),
            _ => false,
        };
        if !ok {
            let shown: String = text.chars().take(160).collect();
            self.1.push(format!(
                "{shown:?}: wanted {field:?}, got {:?}",
                got.map(|_| "reads")
            ));
        }
    }

    #[track_caller]
    fn done(self) {
        assert!(self.1.is_empty(), "{:#?}", self.1);
    }
}

/// T-O1-05 (C2, C3, I2): a file with every field reads as written, inline check arrays and file order included.
#[test]
fn t05_every_field() {
    let b = B::new("t05");
    let (config, unknown) = b.parse(FULL).expect("FULL reads");
    assert_eq!(config, full());
    assert_eq!(unknown, Vec::<String>::new());
    assert_eq!(b.reads(&full_inline()), full());
    let mixed = "v = 1\ntest = [{ name = \"a\", command = \"x\" }]\n[[constraint]]\nname = \"b\"\ncommand = \"y\"\n";
    let mixed = b.reads(mixed);
    assert_eq!(mixed.test, [check("a", "x", ".", 10)]);
    assert_eq!(mixed.constraint, [check("b", "y", ".", 10)]);
    let order: String = ["c", "a", "b"]
        .map(|n| format!("[[test]]\nname = \"{n}\"\ncommand = \"x\"\n"))
        .concat();
    let read = b.reads(&format!("v = 1\n{order}"));
    let names: Vec<&str> = read.test.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["c", "a", "b"]);
    b.put(FULL);
    let got = b.get();
    assert_eq!(got.config, Some(full()));
    assert_eq!(got.status.state, S::ChangedOutside, "nothing is recorded");
}

/// T-O1-07 (C2, H1, AGY-O1-P1): a BOM and CRLF are accepted, `criteria` reads with LF, and each variant has its own hash.
#[test]
fn t07_bom_and_crlf() {
    let b = B::new("t07");
    let mut hashes = Vec::new();
    for text in [
        FULL.to_owned(),
        crlf(FULL),
        format!("\u{feff}{FULL}"),
        bom_crlf(FULL),
    ] {
        assert_eq!(b.reads(&text), full());
        let hash = b.get().status.hash.expect("hash");
        assert_eq!(hash, sha(text.as_bytes()));
        hashes.push(hash);
    }
    hashes.sort();
    hashes.dedup();
    assert_eq!(hashes.len(), 4);
}

/// T-O1-08 (C3, P4): missing fields take their defaults; a check needs a name and a command.
#[test]
fn t08_defaults_and_required() {
    let b = B::new("t08");
    let def = b.reads("v = 1");
    assert_eq!(def, ProjectConfig::default());
    assert_eq!(def.default_mode, ChatMode::Ask);
    assert_eq!(def.gate_retries, 2);
    assert_eq!(def.escalation, Escalation::Ask);
    assert_eq!(def.review_minimum, ReviewLevel::Auto);
    let one = b.reads("v = 1\n[[test]]\nname = \"a\"\ncommand = \"x\"\n");
    assert_eq!(one.test, [check("a", "x", ".", 10)]);
    let mut rows = Rows::new(&b);
    for list in ["test", "constraint"] {
        let good = format!("[[{list}]]\nname = \"a\"\ncommand = \"x\"\n");
        rows.row(
            &format!("v = 1\n[[{list}]]\ncommand = \"x\"\n"),
            Some(&format!("{list}[0].name")),
        );
        rows.row(
            &format!("v = 1\n[[{list}]]\nname = \"b\"\n"),
            Some(&format!("{list}[0].command")),
        );
        rows.row(
            &format!("v = 1\n{good}[[{list}]]\nname = \"b\"\n"),
            Some(&format!("{list}[1].command")),
        );
    }
    rows.done();
}

/// T-O1-10 (C3, C8, P4): a field of the wrong type names the field.
#[test]
fn t10_wrong_type() {
    let b = B::new("t10");
    let in_test = |line: &str| format!("[[test]]\nname = \"a\"\ncommand = \"b\"\n{line}");
    let rows = [
        ("gateRetries = \"2\"".to_owned(), "gateRetries"),
        ("gateRetries = 2.0".to_owned(), "gateRetries"),
        ("defaultMode = 1".to_owned(), "defaultMode"),
        ("escalation = false".to_owned(), "escalation"),
        ("reviewMinimum = []".to_owned(), "reviewMinimum"),
        ("criteria = [\"x\"]".to_owned(), "criteria"),
        ("install = 5".to_owned(), "install"),
        ("testFiles = \"tests/**\"".to_owned(), "testFiles"),
        ("copyIgnored = [\"a\", 1]".to_owned(), "copyIgnored[1]"),
        ("test = \"pnpm test\"".to_owned(), "test"),
        (
            "test = { name = \"a\", command = \"b\" }".to_owned(),
            "test",
        ),
        ("[test]\nname = \"a\"\ncommand = \"b\"".to_owned(), "test"),
        ("constraint = [1]".to_owned(), "constraint[0]"),
        (
            "[[test]]\nname = 5\ncommand = \"b\"".to_owned(),
            "test[0].name",
        ),
        (
            "[[test]]\nname = \"a\"\ncommand = 5".to_owned(),
            "test[0].command",
        ),
        (in_test("timeoutMinutes = \"10\""), "test[0].timeoutMinutes"),
        (in_test("folder = [\".\"]"), "test[0].folder"),
    ];
    for (line, field) in rows {
        let got = b.parse(format!("v = 1\n{line}\n")).expect_err(&line);
        assert_eq!(got, problem(K::WrongType, Some(field)), "{line}");
    }
}

/// T-O1-11 (C3, C8, N2): knob values and ranges at each edge and one past; nothing is clamped.
#[test]
fn t11_knobs() {
    let b = B::new("t11");
    let mut rows = Rows::new(&b);
    for (n, ok) in [
        ("0", true),
        ("10", true),
        ("-1", false),
        ("11", false),
        ("9223372036854775807", false),
    ] {
        rows.row(
            &format!("v = 1\ngateRetries = {n}\n"),
            (!ok).then_some("gateRetries"),
        );
    }
    for (n, ok) in [
        ("1", true),
        ("60", true),
        ("0", false),
        ("61", false),
        ("-5", false),
    ] {
        rows.row(
            &one_test("timeoutMinutes", n),
            (!ok).then_some("test[0].timeoutMinutes"),
        );
    }
    for (field, good, bad) in [
        (
            "defaultMode",
            &["ask", "acceptEdits", "auto"][..],
            &["Ask", "auto ", "acceptedits", "plan", ""][..],
        ),
        (
            "escalation",
            &["ask", "showPlan"][..],
            &["showplan", "plan", ""][..],
        ),
        (
            "reviewMinimum",
            &["auto", "approve", "inspect"][..],
            &["none", "Approve", ""][..],
        ),
    ] {
        for v in good {
            rows.row(&format!("v = 1\n{field} = \"{v}\"\n"), None);
        }
        for v in bad {
            rows.row(&format!("v = 1\n{field} = \"{v}\"\n"), Some(field));
        }
    }
    rows.done();
    let knobs = b.reads(
        "v = 1\ndefaultMode = \"auto\"\nescalation = \"showPlan\"\nreviewMinimum = \"inspect\"\ngateRetries = 0\n",
    );
    assert_eq!(knobs.default_mode, ChatMode::Auto);
    assert_eq!(knobs.escalation, Escalation::ShowPlan);
    assert_eq!(knobs.review_minimum, ReviewLevel::Inspect);
    assert_eq!(knobs.gate_retries, 0);
    let huge = b.parse("v = 1\ngateRetries = 99999999999999999999\n");
    assert_eq!(
        huge.expect_err("outside TOML's range"),
        problem(K::Syntax, None)
    );
}

/// T-O1-12 (C3, C5, Z17): check names, their length in characters, their ends, and uniqueness across both lists.
#[test]
fn t12_names() {
    let b = B::new("t12");
    let mut rows = Rows::new(&b);
    let combining = |n: usize| format!("e{}", "\u{301}".repeat(n));
    for name in [
        "a".to_owned(),
        "x".repeat(80),
        "\u{1f9ea}".repeat(80),
        combining(79),
        "unit tests".to_owned(),
        "a\tb".to_owned(),
    ] {
        rows.row(&one_test("name", &q(&name)), None);
    }
    for name in [
        "x".repeat(81),
        "\u{1f9ea}".repeat(81),
        combining(80),
        String::new(),
        "   ".to_owned(),
        " a".to_owned(),
        "a ".to_owned(),
        "a\t".to_owned(),
        "\ta".to_owned(),
        "a\nb".to_owned(),
        "a\rb".to_owned(),
    ] {
        rows.row(&one_test("name", &q(&name)), Some("test[0].name"));
    }
    let two = |a: (&str, &str), z: (&str, &str)| {
        let t = |(list, name): (&str, &str)| {
            format!("[[{list}]]\nname = {}\ncommand = \"c\"\n", q(name))
        };
        format!("v = 1\n{}{}", t(a), t(z))
    };
    rows.row(
        &two(("test", "unit"), ("test", "unit")),
        Some("test[1].name"),
    );
    rows.row(
        &two(("test", "unit"), ("constraint", "unit")),
        Some("constraint[0].name"),
    );
    rows.row(&two(("test", "Unit"), ("constraint", "unit")), None);
    rows.row(&two(("test", "\u{e9}"), ("test", "e\u{301}")), None);
    rows.done();
}

/// T-O1-13 (C3, C5): check commands and the install command; an empty install is none, and outer spaces are kept.
#[test]
fn t13_commands() {
    let b = B::new("t13");
    let mut rows = Rows::new(&b);
    let install = |v: &str| format!("v = 1\ninstall = {}\n", q(v));
    for v in [
        "x".to_owned(),
        "x".repeat(500),
        "\u{1f9ea}".repeat(500),
        " pnpm test ".to_owned(),
        "pnpm test # x".to_owned(),
        "a\tb".to_owned(),
        "a \"q\" 'p' \\ $X %Y%".to_owned(),
    ] {
        rows.row(&one_test("command", &q(&v)), None);
        rows.row(&install(&v), None);
    }
    for v in [
        " ".to_owned(),
        "\t".to_owned(),
        "x".repeat(501),
        "pnpm test\nrm -rf x".to_owned(),
        "a\rb".to_owned(),
    ] {
        rows.row(&one_test("command", &q(&v)), Some("test[0].command"));
        rows.row(&install(&v), Some("install"));
    }
    rows.row(&one_test("command", "\"\""), Some("test[0].command"));
    rows.row(&install(""), None);
    rows.done();
    assert_eq!(b.reads(&install(" pnpm i ")).install, " pnpm i ");
    let kept = b.reads(&one_test("command", "\" pnpm test \""));
    assert_eq!(kept.test[0].command, " pnpm test ");
}

/// T-O1-14 (C3, Z1, Z16): the folder rule; whether the folder exists is never checked.
#[test]
fn t14_folder() {
    let b = B::new("t14");
    let mut rows = Rows::new(&b);
    for v in [
        ".",
        "a",
        "src",
        "packages/web",
        r"packages\web",
        "a b/c",
        ".hidden",
        "...x/y",
        "\u{e9}/\u{fc}",
        "does-not-exist",
        &"x".repeat(260),
    ] {
        rows.row(&one_test("folder", &q(v)), None);
    }
    for v in [
        &"x".repeat(261),
        "",
        " ",
        " src",
        "src ",
        r"C:\x",
        "C:x",
        "a:b",
        "src:stream",
        "/abs",
        r"\abs",
        r"\\server\share",
        "//server/share",
        "..",
        r"..\x",
        "a/../b",
        r"a\..\b",
        ".. ",
        "a.",
        "a /b",
        "a./b",
        r"a\b.",
        "a//b",
        r"a\\b",
        "a/",
        r"a\",
        "./src",
        "src/.",
        "a/./b",
        r".\src",
        "a\nb",
        "a\u{7}b",
    ] {
        rows.row(&one_test("folder", &q(v)), Some("test[0].folder"));
    }
    rows.done();
}

/// T-O1-15, 86 (C3, C5, Z11, Z19, I2): `criteria`, its length with each line break as one character, and when it counts as none.
#[test]
fn t15_criteria() {
    let b = B::new("t15");
    let line = |v: &str| format!("v = 1\ncriteria = {v}\n");
    let has = |text: &str| !b.reads(text).criteria.trim().is_empty();
    for none in ["v = 1\n", "v = 1\ncriteria = \"\"\n"] {
        assert_eq!(b.reads(none).criteria, "");
    }
    assert!(!has(&line(r#""  \n\t ""#)));
    assert!(!has(&line(r#""\r\n\t""#)));
    assert!(has(&line("\" x \"")));
    let mut rows = Rows::new(&b);
    rows.row(&line(&q(&"x\n".repeat(500))), None);
    rows.row(&line(&q(&"\u{1f9ea}".repeat(1000))), None);
    rows.row(&line(r#""a\r\nb""#), None);
    rows.row(&line(r#""a\tb""#), None);
    rows.row(&line("\"a\tb\""), None);
    rows.row(&line(&q(&"x".repeat(1001))), Some("criteria"));
    for bad in [
        r#""a\rb""#,
        r#""a\r\r\nb""#,
        r#""a\u0000b""#,
        r#""a\u001bb""#,
        r#""a\u007fb""#,
        r#""a\u0085b""#,
    ] {
        rows.row(&line(bad), Some("criteria"));
    }
    for (n, field) in [(999, None), (1000, Some("criteria"))] {
        let x = "x".repeat(n);
        let multi = line(&format!("\"\"\"\n{x}\n\"\"\""));
        rows.row(&multi, field);
        rows.row(&crlf(&multi), field);
        rows.row(&line(&format!("\"{x}\\r\\n\"")), field);
    }
    rows.done();
    let bidi = b.reads(&line(r#""a\u202eb\u200b""#));
    assert_eq!(bidi.criteria, "a\u{202e}b\u{200b}");
    assert_eq!(b.reads(&line(r#""a\r\nb""#)).criteria, "a\nb");
}

/// T-O1-16 (C3, O1-Q2): 20 checks per list read, 21 name the bare list.
#[test]
fn t16_check_counts() {
    let b = B::new("t16");
    let tables = |list: &str, n: usize| -> String {
        (0..n)
            .map(|i| format!("[[{list}]]\nname = \"{list}{i}\"\ncommand = \"c\"\n"))
            .collect()
    };
    let inline = |list: &str, n: usize| {
        let items: Vec<String> = (0..n)
            .map(|i| format!("{{ name = \"{list}{i}\", command = \"c\" }}"))
            .collect();
        format!("{list} = [{}]\n", items.join(", "))
    };
    let mut rows = Rows::new(&b);
    for make in [
        &tables as &dyn Fn(&str, usize) -> String,
        &inline as &dyn Fn(&str, usize) -> String,
    ] {
        let file = |t, c| format!("v = 1\n{}{}", make("test", t), make("constraint", c));
        rows.row(&file(20, 20), None);
        rows.row(&file(21, 0), Some("test"));
        rows.row(&file(0, 21), Some("constraint"));
    }
    rows.done();
}

/// T-O1-17 (C4, O1-Q2): a glob's length and whitespace, and a list's length, in each of the four lists.
#[test]
fn t17_glob_lists() {
    let b = B::new("t17");
    let mut rows = Rows::new(&b);
    for list in LISTS {
        let file = |entries: &[String]| {
            let entries: Vec<String> = entries.iter().map(|e| q(e)).collect();
            format!("v = 1\n{list} = [{}]\n", entries.join(", "))
        };
        let many = |n: usize| -> Vec<String> { (0..n).map(|i| format!("g{i}")).collect() };
        let at = |i: usize, e: &str| {
            let mut all = many(i);
            all.push(e.to_owned());
            file(&all)
        };
        rows.row(&file(&[]), None);
        rows.row(&file(&many(200)), None);
        rows.row(&file(&many(201)), Some(list));
        rows.row(&at(0, "a"), None);
        rows.row(&at(0, &"x".repeat(300)), None);
        rows.row(&at(0, &"\u{e9}".repeat(300)), None);
        rows.row(&at(3, &"x".repeat(301)), Some(&format!("{list}[3]")));
        for (i, bad) in ["", " ", " tests/**", "tests/** "].iter().enumerate() {
            rows.row(&at(i, bad), Some(&format!("{list}[{i}]")));
        }
    }
    rows.done();
}

/// T-O1-18 (C4, S22, Z2): the glob forms, in each of the four lists.
#[test]
fn t18_glob_forms() {
    let b = B::new("t18");
    let mut rows = Rows::new(&b);
    for list in LISTS {
        let file = |e: &str| format!("v = 1\n{list} = [{}]\n", q(e));
        for good in [
            "tests/**",
            "**/*_test.go",
            ".github/workflows/**",
            r"src\auth\**",
            "[ab].txt",
            "\u{e9}/**",
            "a",
            "/jest.config.js",
            "~name/x",
            "a~b",
        ] {
            rows.row(&file(good), None);
        }
        for bad in [
            "!src/**",
            "src/[a",
            "..",
            "a/../b",
            r"a\..\b",
            "../x",
            "~",
            "~/x",
            r"~\x",
            "C:/x",
            r"C:\x",
            "c:",
            "C:foo",
            "a:b",
            r"\\server\share",
            "//server/share",
            "/",
            r"\",
            "/.",
            "a//b",
            r"a\\b",
            "a\u{7}b",
        ] {
            rows.row(&file(bad), Some(&format!("{list}[0]")));
        }
    }
    rows.done();
}

/// T-O1-20 (C5, Z11, Z20): control characters are refused in every field, tabs and bidi controls are not, and unknown keys are never checked.
#[test]
fn t20_control_characters() {
    let b = B::new("t20");
    let mut rows = Rows::new(&b);
    for c in [
        '\u{0}', '\u{1}', '\u{7}', '\u{1b}', '\u{7f}', '\u{80}', '\u{85}', '\u{9f}',
    ] {
        let v = q(&format!("a{c}b"));
        for attribute in ["name", "command", "folder"] {
            rows.row(
                &one_test(attribute, &v),
                Some(&format!("test[0].{attribute}")),
            );
        }
        for field in ["install", "criteria"] {
            rows.row(&format!("v = 1\n{field} = {v}\n"), Some(field));
        }
        for list in LISTS {
            rows.row(
                &format!("v = 1\n{list} = [{v}]\n"),
                Some(&format!("{list}[0]")),
            );
        }
    }
    for tabbed in [
        one_test("name", "\"a\\tb\""),
        one_test("command", "\"a\\tb\""),
        "v = 1\ninstall = \"a\\tb\"\n".to_owned(),
        "v = 1\ncriteria = \"a\\tb\"\n".to_owned(),
    ] {
        rows.row(&tabbed, None);
    }
    rows.done();
    let odd = "a\u{202e}\u{2066}\u{200b}\u{feff}b";
    let read = b.reads(&format!(
        "v = 1\ncriteria = \"{odd}\"\ntestFiles = [\"{odd}\"]\n[[test]]\nname = \"{odd}\"\ncommand = \"{odd}\"\n"
    ));
    assert_eq!(read.criteria, odd);
    assert_eq!(read.test_files, [odd]);
    assert_eq!(read.test, [check(odd, odd, ".", 10)]);
    let (_, unknown) = b
        .parse("v = 1\nfutureKnob = \"a\\u0007b\"\n\"a\\u0007b\" = 1\n")
        .expect("unknown keys are not checked");
    assert_eq!(unknown.len(), 2, "{unknown:?}");
    assert!(unknown.contains(&"futureKnob".to_owned()));
}

/// T-O1-26 (C6, C7, P4): unknown keys at every level are ignored and listed, sorted, at most 100; C7's names are unknown keys.
#[test]
fn t26_unknown_keys() {
    let b = B::new("t26");
    let (config, unknown) = b.parse(noted()).expect("FULL-NOTED reads");
    assert_eq!(config, full());
    assert_eq!(unknown, ["extra", "futureKnob", "test[0].retries"]);
    let (_, unknown) = b
        .parse(
            "v = 1\n[[test]]\nname = \"a\"\ncommand = \"c\"\n[test.env]\nX = \"1\"\n[[constraint]]\nname = \"b\"\ncommand = \"c\"\n[[constraint]]\nname = \"d\"\ncommand = \"c\"\nzed = 1\nalpha = 2\n[extra.sub]\ny = 1\n",
        )
        .expect("reads");
    assert_eq!(
        unknown,
        [
            "constraint[1].alpha",
            "constraint[1].zed",
            "extra",
            "test[0].env"
        ]
    );
    let left_out = [
        "completionJudge",
        "defaultCriterion",
        "installTimeoutMinutes",
        "isolation",
        "judge",
        "memorySeeds",
        "planReview",
        "preferences",
        "runWithoutAsking",
        "shell",
        "testWriter",
    ];
    let values = [
        "true",
        "\"!/..\"",
        "[1, \"a\", { b = 2 }]",
        "-1.5",
        "1979-05-27",
    ];
    let text: String = left_out
        .iter()
        .zip(values.iter().cycle())
        .map(|(k, v)| format!("{k} = {v}\n"))
        .collect();
    let (config, unknown) = b.parse(format!("v = 1\n{text}")).expect("reads");
    assert_eq!(config, ProjectConfig::default(), "C7: no effect");
    assert_eq!(unknown, left_out);
    for n in [100, 150] {
        let keys: Vec<String> = (0..n).map(|i| format!("k{i:03}")).collect();
        let text: String = keys.iter().rev().map(|k| format!("{k} = 1\n")).collect();
        let (_, unknown) = b.parse(format!("v = 1\n{text}")).expect("reads");
        assert_eq!(unknown, keys[..100]);
    }
    b.put("v = 1\nfutureKnob = 1\ngateRetries = 11\n");
    assert_eq!(b.get().status.unknown_keys, Vec::<String>::new());
}

/// T-O1-27 (C3, C4): every value at its cap, and every minimum, reads, and a `set` of them comes back unchanged.
#[test]
fn t27_caps_and_minimums() {
    let b = B::new("t27");
    b.set_ok(&cap());
    let got = b.get();
    assert_eq!(got.status.state, S::Ok);
    assert_eq!(got.config, Some(cap()));
    let least = b.reads(
        "v = 1\ngateRetries = 0\ninstall = \"i\"\ncriteria = \"c\"\ntestFiles = [\"t\"]\n[[test]]\nname = \"n\"\ncommand = \"c\"\nfolder = \"f\"\ntimeoutMinutes = 1\n",
    );
    assert_eq!(least.test, [check("n", "c", "f", 1)]);
    assert_eq!((least.gate_retries, least.install.as_str()), (0, "i"));
}

/// T-O1-93 (C4, H6, Z25): a glob given twice reads, counts and is written as sent, and lists compare as sets.
#[test]
fn t93_duplicate_globs() {
    let b = B::new("t93");
    let file = |entries: &str| format!("v = 1\ntestFiles = [{entries}]\n");
    let twice = file("\"a/**\", \"a/**\"");
    assert_eq!(b.reads(&twice).test_files, ["a/**", "a/**"]);
    let many = |n: usize| file(&vec!["\"a/**\""; n].join(", "));
    assert_eq!(b.reads(&many(200)).test_files.len(), 200);
    assert_eq!(
        b.parse(many(201)).expect_err("201"),
        problem(K::InvalidValue, Some("testFiles"))
    );
    assert_eq!(b.changes(&file("\"a/**\""), &twice), []);
    let removed = change(
        "testFiles",
        None,
        None,
        ConfigChangeKind::Removed,
        Some("a/**"),
        None,
    );
    assert_eq!(b.changes(&twice, &file("")), [removed]);
    let b = B::new("t93-set");
    let config = ProjectConfig {
        critical_paths: strings(&["x/**", "x/**"]),
        ..ProjectConfig::default()
    };
    b.set_ok(&config);
    assert_eq!(b.get().config, Some(config));
    assert_eq!(b.text().matches("x/**").count(), 2);
}
