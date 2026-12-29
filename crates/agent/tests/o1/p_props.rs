//! Property cases over generated files and values, 2,000 each with fixed seeds: T-O1-28, 45 and 70.

use svapna_protocol::{
    ChatMode, ConfigProblemKind as K, Escalation, ProjectCheck, ProjectConfig, ReviewLevel,
};

use crate::h::*;
use crate::private;

/// A small deterministic generator for the property cases.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() >> 33).expect("31 bits") % n
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

const CASES: usize = 2_000;

const PIECES: [&str; 28] = [
    "a",
    "B",
    "7",
    " ",
    "\"",
    "\\",
    "#",
    "[",
    "]",
    "=",
    "'",
    "'''",
    "\"\"\"",
    "\t",
    "\u{202e}",
    "\u{200b}",
    "\u{e9}",
    "\u{1f9ea}",
    "{",
    "}",
    ",",
    ".",
    "-",
    "$",
    "\\u0041",
    "\\n",
    "v = 2",
    "[[test]]",
];

/// One line of awkward text with no space at its ends, 1 to `max` pieces.
fn line(rng: &mut Rng, max: usize) -> String {
    loop {
        let n = 1 + rng.below(max);
        let text: String = (0..n).map(|_| *rng.pick(&PIECES)).collect();
        if text.trim() == text && !text.is_empty() {
            return text;
        }
    }
}

fn criteria(rng: &mut Rng) -> String {
    (0..rng.below(4))
        .map(|_| {
            let text = line(rng, 5);
            if rng.one_in(3) { text } else { text + "\n" }
        })
        .collect()
}

fn globs(rng: &mut Rng) -> Vec<String> {
    let all = [
        "tests/**",
        "**/*_test.go",
        "a",
        "#x",
        "'''",
        "a\"b",
        "= 1",
        "src\\x",
        "\u{e9}/*",
        "a,b",
    ];
    (0..rng.below(4))
        .map(|_| (*rng.pick(&all)).to_owned())
        .collect()
}

fn checks(rng: &mut Rng, names: &mut Vec<String>) -> Vec<ProjectCheck> {
    (0..rng.below(4))
        .filter_map(|_| {
            let name = line(rng, 3);
            if names.contains(&name) {
                return None;
            }
            names.push(name.clone());
            let folder = *rng.pick(&[".", "src", "a b/c", "x\\y", "#"]);
            let minutes = i64::try_from(1 + rng.below(60)).expect("small");
            Some(check(&name, &line(rng, 6), folder, minutes))
        })
        .collect()
}

fn config(rng: &mut Rng) -> ProjectConfig {
    let mut names = Vec::new();
    ProjectConfig {
        test: checks(rng, &mut names),
        constraint: checks(rng, &mut names),
        criteria: criteria(rng),
        test_files: globs(rng),
        check_config: globs(rng),
        critical_paths: globs(rng),
        copy_ignored: globs(rng),
        install: if rng.one_in(3) {
            String::new()
        } else {
            line(rng, 6)
        },
        default_mode: *rng.pick(&[ChatMode::Ask, ChatMode::AcceptEdits, ChatMode::Auto]),
        gate_retries: i64::try_from(rng.below(11)).expect("small"),
        escalation: *rng.pick(&[Escalation::Ask, Escalation::ShowPlan]),
        review_minimum: *rng.pick(&[
            ReviewLevel::Auto,
            ReviewLevel::Approve,
            ReviewLevel::Inspect,
        ]),
    }
}

/// Another config near `old`: some checks kept, changed, dropped, added or moved.
fn near(rng: &mut Rng, old: &ProjectConfig) -> ProjectConfig {
    let mut new = config(rng);
    let mut keep = |list: &[ProjectCheck], fresh: Vec<ProjectCheck>| {
        let mut out: Vec<ProjectCheck> = Vec::new();
        for c in list {
            match rng.below(4) {
                0 => {}
                1 => out.push(ProjectCheck {
                    command: line(rng, 4),
                    ..c.clone()
                }),
                _ => out.push(c.clone()),
            }
        }
        out.extend(fresh);
        if rng.one_in(2) {
            rng.shuffle(&mut out);
        }
        out
    };
    new.test = keep(&old.test, new.test);
    new.constraint = keep(&old.constraint, new.constraint);
    let mut names: Vec<String> = Vec::new();
    let mut unique = |c: &ProjectCheck| {
        let fresh = !names.contains(&c.name);
        names.push(c.name.clone());
        fresh
    };
    new.test.retain(&mut unique);
    new.constraint.retain(&mut unique);
    if rng.one_in(2) {
        new.criteria.clone_from(&old.criteria);
        new.test_files.clone_from(&old.test_files);
        new.install.clone_from(&old.install);
    }
    new
}

fn list(entries: &[String]) -> String {
    let entries: Vec<String> = entries.iter().map(|e| q(e)).collect();
    format!("[{}]", entries.join(", "))
}

fn wire<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("json")
}

fn check_keys(c: &ProjectCheck) -> Vec<String> {
    vec![
        format!("name = {}", q(&c.name)),
        format!("command = {}", q(&c.command)),
        format!("folder = {}", q(&c.folder)),
        format!("timeoutMinutes = {}", c.timeout_minutes),
    ]
}

/// A hand-written-looking file for `config`, with the unknown keys it should list and the names of the checks that hold one.
fn written(rng: &mut Rng, config: &ProjectConfig) -> (String, bool, Vec<String>) {
    let mut keys = vec![
        "v = 1".to_owned(),
        format!("defaultMode = {}", wire(&config.default_mode)),
        format!("gateRetries = {}", config.gate_retries),
        format!("escalation = {}", wire(&config.escalation)),
        format!("reviewMinimum = {}", wire(&config.review_minimum)),
        format!("criteria = {}", q(&config.criteria)),
        format!("testFiles = {}", list(&config.test_files)),
        format!("checkConfig = {}", list(&config.check_config)),
        format!("criticalPaths = {}", list(&config.critical_paths)),
        format!("copyIgnored = {}", list(&config.copy_ignored)),
        format!("install = {}", q(&config.install)),
    ];
    let unknown = rng.one_in(2);
    if unknown {
        keys.push("future = { a = [1, 2] }".to_owned());
    }
    let mut tables = Vec::new();
    let mut marked = Vec::new();
    for (name, checks) in [("test", &config.test), ("constraint", &config.constraint)] {
        let mut mark = |c: &ProjectCheck, rng: &mut Rng| {
            let mut keys = check_keys(c);
            if rng.one_in(3) {
                marked.push(c.name.clone());
                keys.push("mine = 1".to_owned());
            }
            rng.shuffle(&mut keys);
            keys
        };
        if rng.one_in(3) {
            let items: Vec<String> = checks
                .iter()
                .map(|c| format!("{{ {} }}", mark(c, rng).join(", ")))
                .collect();
            keys.push(format!("{name} = [{}]", items.join(", ")));
        } else {
            for c in checks {
                let note = if rng.one_in(2) { "# a check\n" } else { "" };
                tables.push(format!("{note}[[{name}]]\n{}\n", mark(c, rng).join("\n")));
            }
        }
    }
    rng.shuffle(&mut keys);
    let mut text = String::new();
    if rng.one_in(3) {
        text.push_str("# first line\n\n");
    }
    for key in keys {
        text.push_str(&key);
        text.push_str(if rng.one_in(4) { " # a note\n" } else { "\n" });
        if rng.one_in(5) {
            text.push('\n');
        }
    }
    for table in tables {
        text.push('\n');
        text.push_str(&table);
    }
    (text, unknown, marked)
}

/// T-O1-45 (W6, C6, W2): an edited file reads as the values sent, with its unknown keys, line ends and BOM.
#[test]
fn p45_edits_read_back() {
    let mut rng = Rng(0x0145_c0de);
    for case in 0..CASES {
        let old = config(&mut rng);
        let new = near(&mut rng, &old);
        let (text, unknown, marked) = written(&mut rng, &old);
        let text = if rng.one_in(2) { crlf(&text) } else { text };
        let (read, _) = private::parse(&text).unwrap_or_else(|p| panic!("{case}: {p:?}\n{text}"));
        assert_eq!(read, old, "{case}\n{text}");
        assert_eq!(
            private::edit(&text, &old, &old).as_deref(),
            Some(text.as_str()),
            "{case}: no change"
        );
        let after =
            private::edit(&text, &old, &new).unwrap_or_else(|| panic!("{case}: no edit\n{text}"));
        let (read, unknown_read) =
            private::parse(&after).unwrap_or_else(|p| panic!("{case}: {p:?}\n{text}\n=>\n{after}"));
        assert_eq!(read, new, "{case}\n{text}\n=>\n{after}");
        let mut want: Vec<String> = Vec::new();
        for (list, old, new) in [
            ("test", &old.test, &new.test),
            ("constraint", &old.constraint, &new.constraint),
        ] {
            for (i, c) in new.iter().enumerate() {
                if marked.contains(&c.name) && old.iter().any(|o| o.name == c.name) {
                    want.push(format!("{list}[{i}].mine"));
                }
            }
        }
        want.extend(unknown.then(|| "future".to_owned()));
        want.sort();
        assert_eq!(unknown_read, want, "{case}\n{text}\n=>\n{after}");
        let breaks = after.matches('\n').count();
        let crlfs = after.matches("\r\n").count();
        let want = if text.contains("\r\n") { breaks } else { 0 };
        assert_eq!(crlfs, want, "{case}: line ends\n{after:?}");
    }
}

/// T-O1-70 (W2, W5, C6): awkward values in a new file read back exactly, and then through the book in an existing one.
#[test]
fn p70_values_stay_values() {
    let mut rng = Rng(0x0170_c0de);
    for case in 0..CASES {
        let values = config(&mut rng);
        let text = private::new_file(&values);
        let (read, unknown_read) =
            private::parse(&text).unwrap_or_else(|p| panic!("{case}: {p:?}\n{text}"));
        assert_eq!(read, values, "{case}\n{text}");
        assert_eq!(unknown_read, Vec::<String>::new(), "{case}\n{text}");
        assert!(!text.contains('\r'), "{case}");
    }
    let b = B::new("p70");
    let mut values = config(&mut rng);
    for _ in 0..100 {
        b.set_ok(&values);
        let got = b.get();
        assert_eq!(got.config.as_ref(), Some(&values), "{}", b.text());
        assert_eq!(got.status.unknown_keys, Vec::<String>::new());
        values = near(&mut rng, &values);
    }
}

/// T-O1-28 (C8, N2): one broken value makes the whole file unreadable and names the field.
#[test]
fn p28_one_broken_value() {
    let mut rng = Rng(0x0128_c0de);
    for case in 0..CASES {
        let mut values = config(&mut rng);
        values.test.insert(0, check("broken", "c", ".", 10));
        let field = match rng.below(8) {
            0 => {
                values.gate_retries = 11 + i64::try_from(rng.below(90)).expect("small");
                "gateRetries"
            }
            1 => {
                values.test[0].timeout_minutes = 0;
                "test[0].timeoutMinutes"
            }
            2 => {
                values.test[0].name = "x ".to_owned();
                "test[0].name"
            }
            3 => {
                values.test[0].command = "x".repeat(501);
                "test[0].command"
            }
            4 => {
                values.test[0].folder = "a/../b".to_owned();
                "test[0].folder"
            }
            5 => {
                values.criteria = "x\u{7}".to_owned();
                "criteria"
            }
            6 => {
                values.check_config.insert(0, "C:/x".to_owned());
                "checkConfig[0]"
            }
            _ => {
                values.install = "x".repeat(501);
                "install"
            }
        };
        let (text, _, _) = written(&mut rng, &values);
        let got = private::parse(&text);
        let problem_found = got.err().unwrap_or_else(|| panic!("{case}: reads\n{text}"));
        assert_eq!(
            problem_found,
            problem(K::InvalidValue, Some(field)),
            "{case}\n{text}"
        );
        let refused = private::validate(&values).expect_err("values");
        assert_eq!(refused, problem_found, "{case}");
    }
}
