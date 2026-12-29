//! How a `set` edits the text (W2, W6, Z12, Z17, Z26, Z27): T-O1-44 to 47 and 70.

use svapna_protocol::{ChatMode, Escalation, ProjectConfig, ProjectConfigState as S};

use crate::h::*;
use crate::private;

/// NOTED with replacements, each of which must be in it.
fn noted_with(rows: &[(&str, &str)]) -> String {
    let mut text = noted_lf();
    for (old, new) in rows {
        assert_eq!(text.matches(old).count(), 1, "{old}");
        text = text.replace(old, new);
    }
    bom_crlf(&text)
}

/// FULL's values with one change.
fn full_but(f: impl FnOnce(&mut ProjectConfig)) -> ProjectConfig {
    let mut config = full();
    f(&mut config);
    config
}

const UNIT_TABLE: &str = "# about the unit tests\n[[test]]\nname = \"unit tests\"\ncommand = \"pnpm test\" # run them all\nfolder = \".\"\ntimeoutMinutes = 10\nretries = 1\n\n";
const TYPES_TABLE: &str =
    "# about the types\n[[constraint]]\nname = \"types\"\ncommand = \"pnpm tsc --noEmit\"\n\n";

/// T-O1-44 (W2, W6, C6, S13): one knob changed keeps every other byte, and the state file follows.
#[test]
fn t44_round_trip() {
    let b = B::new("t44");
    let after = b.edit(&noted(), &full_but(|c| c.gate_retries = 4));
    assert_eq!(after, noted_with(&[("gateRetries = 2", "gateRetries = 4")]));
    let state = b.st_json();
    assert_eq!(state["v"], 1);
    assert_eq!(state["hash"], sha(after.as_bytes()));
    assert_eq!(state["text"], after);
    assert!(state["at"].is_string());
    let status = b.get().status;
    assert_eq!(
        status.unknown_keys,
        ["extra", "futureKnob", "test[0].retries"]
    );
    b.no_temp();
}

/// T-O1-45 (W6, S35, Z17): each kind of field edited in FULL-NOTED.
#[test]
fn t45_each_field() {
    let b = B::new("t45");
    b.put(noted());
    b.ack();
    b.set_ok(&full());
    assert_eq!(b.text(), noted(), "the same values");
    assert_eq!(
        b.edit(&noted(), &full_but(|c| c.install = "pnpm i".to_owned())),
        noted_with(&[("\"pnpm install --frozen-lockfile\" #", "\"pnpm i\" #")])
    );
    let no_escalation = ("escalation = \"ask\"       # ask or showPlan\n", "");
    assert_eq!(
        b.edit(
            &noted_with(&[no_escalation]),
            &full_but(|c| c.gate_retries = 4)
        ),
        noted_with(&[no_escalation, ("gateRetries = 2", "gateRetries = 4")]),
        "an absent, unchanged key stays absent"
    );
    assert_eq!(
        b.edit(
            &noted_with(&[("copyIgnored = [\".env\"]\n", "")]),
            &full_but(|c| c.copy_ignored = strings(&[".env", ".env.local"]))
        ),
        noted_with(&[("[\".env\"]", "[\".env\", \".env.local\"]")]),
        "a new key after the last top-level key"
    );
    let old_files = "testFiles = [\n  \"tests/**\", # the test tree\n  \"**/*_test.go\",\n]";
    assert_eq!(
        b.edit(
            &noted(),
            &full_but(|c| c.test_files = strings(&["spec/**"]))
        ),
        noted_with(&[(old_files, "testFiles = [\"spec/**\"]")])
    );
    assert_eq!(
        b.edit(
            &noted(),
            &full_but(|c| c.test[0].command = "pnpm t".to_owned())
        ),
        noted_with(&[("\"pnpm test\" #", "\"pnpm t\" #")]),
        "a kept check's table keeps its comments and unknown keys"
    );
}

/// T-O1-45 (W6, Z17): checks reordered, removed and renamed.
#[test]
fn t45_checks() {
    let b = B::new("t45-checks");
    let second = "# about e2e\n[[test]]\nname = \"e2e\"\ncommand = \"pnpm e2e\" # slow\n\n";
    let two = noted_with(&[(UNIT_TABLE, &format!("{UNIT_TABLE}{second}"))]);
    let after = b.edit(
        &two,
        &full_but(|c| c.test.insert(0, check("e2e", "pnpm e2e", ".", 10))),
    );
    assert_eq!(
        after,
        noted_with(&[(UNIT_TABLE, &format!("{second}{UNIT_TABLE}"))])
    );
    let after = b.edit(&noted(), &full_but(|c| c.constraint.clear()));
    let keyed = "copyIgnored = [\".env\"]\nconstraint = []\n";
    assert_eq!(
        after,
        noted_with(&[(TYPES_TABLE, ""), ("copyIgnored = [\".env\"]\n", keyed)]),
        "the table goes with the comment above it"
    );
    for name in ["unit", "Unit Tests"] {
        let after = b.edit(&noted(), &full_but(|c| c.test[0].name = name.to_owned()));
        assert!(!after.contains("retries = 1"), "{after}");
        assert!(!after.contains("\"unit tests\""), "{after}");
        assert!(!after.contains("run them all"), "{after}");
        assert!(after.contains(&crlf(TYPES_TABLE)), "{after}");
        let (top, tables) = noted_lf()
            .split_once("# about the unit tests")
            .map(|(t, r)| (bom_crlf(t), crlf(r)))
            .expect("the tables");
        assert!(after.starts_with(&top), "{after}");
        assert!(tables.contains("# the end") && after.contains("# the end"));
    }
    let mut none = full();
    none.test.clear();
    none.constraint.clear();
    let after = b.edit(&noted(), &none);
    assert!(after.contains("\r\ntest = []\r\n"), "{after}");
    assert!(after.contains("\r\nconstraint = []\r\n"), "{after}");
    assert!(!after.contains("[["), "{after}");
}

/// T-O1-45 (W6, Z26): where the keys a file lacked go.
#[test]
fn t45_new_keys() {
    let b = B::new("t45-keys");
    let without = [
        (
            "defaultMode = \"ask\"      # ask, acceptEdits or auto\n",
            "",
        ),
        ("escalation = \"ask\"       # ask or showPlan\n", ""),
    ];
    let mut with = without.to_vec();
    with.push((
        "copyIgnored = [\".env\"]\n",
        "copyIgnored = [\".env\"]\ndefaultMode = \"acceptEdits\"\nescalation = \"showPlan\"\n",
    ));
    let after = b.edit(
        &noted_with(&without),
        &full_but(|c| {
            c.default_mode = ChatMode::AcceptEdits;
            c.escalation = Escalation::ShowPlan;
        }),
    );
    assert_eq!(after, noted_with(&with));
    let one = ProjectConfig {
        test: vec![check("a", "c", ".", 10)],
        ..ProjectConfig::default()
    };
    let tables = "[[test]]\nname = \"a\"\ncommand = \"c\"\n";
    let after = b.edit(
        &format!("v = 1\n{tables}"),
        &ProjectConfig {
            copy_ignored: strings(&[".env"]),
            install: "i".to_owned(),
            default_mode: ChatMode::Auto,
            ..one.clone()
        },
    );
    assert_eq!(
        after,
        format!(
            "v = 1\ndefaultMode = \"auto\"\ninstall = \"i\"\ncopyIgnored = [\".env\"]\n{tables}"
        )
    );
    let head = "v = 1\ncriteria = \"\"\"\na\nb\n\"\"\"\n";
    let after = b.edit(
        &format!("{head}\n{tables}"),
        &ProjectConfig {
            criteria: "a\nb\n".to_owned(),
            gate_retries: 5,
            ..one.clone()
        },
    );
    assert_eq!(after, format!("{head}gateRetries = 5\n\n{tables}"));
    let after = b.edit(
        "\u{feff}# one\n# two\n\nv = 1\n",
        &ProjectConfig {
            gate_retries: 5,
            ..ProjectConfig::default()
        },
    );
    assert_eq!(after, "\u{feff}# one\n# two\n\nv = 1\ngateRetries = 5\n");
    let after = b.edit(
        "v = 1",
        &ProjectConfig {
            gate_retries: 3,
            ..ProjectConfig::default()
        },
    );
    assert_eq!(after, "v = 1\ngateRetries = 3\n");
}

/// T-O1-45 (Z26): with no top-level key, a new key goes after the leading comment block and before the first table header.
#[test]
fn t45_no_top_level_key() {
    let old = ProjectConfig {
        test: vec![check("a", "c", ".", 10)],
        ..ProjectConfig::default()
    };
    let new = ProjectConfig {
        gate_retries: 5,
        ..old.clone()
    };
    let tables = "[[test]]\nname = \"a\"\ncommand = \"c\"\n";
    let text = format!("# one\n# two\n\n{tables}");
    let after = private::edit(&text, &old, &new).expect("edits");
    let at = after.find("gateRetries = 5\n").expect("the new key");
    assert!(after.starts_with("# one\n# two\n"), "{after}");
    assert!(at < after.find("[[test]]").expect("table"), "{after}");
}

/// T-O1-45 (W6): inline check arrays keep their bytes until their list changes, and then keep unknown keys.
#[test]
fn t45_inline_arrays() {
    let b = B::new("t45-inline");
    let text = full_inline().replace("timeoutMinutes = 10 }", "timeoutMinutes = 10, x = 1 }");
    b.put(&text);
    b.ack();
    b.set_ok(&full());
    assert_eq!(b.text(), text);
    let after = b.edit(
        &text,
        &full_but(|c| c.test.push(check("e2e", "pnpm e2e", ".", 10))),
    );
    let constraint = "constraint = [{ name = \"types\", command = \"pnpm tsc --noEmit\" }]\n";
    assert!(after.contains(constraint), "{after}");
    assert_eq!(after.matches("[[test]]").count(), 2, "{after}");
    assert!(!after.contains("test = ["), "{after}");
    assert_eq!(b.get().status.unknown_keys, ["test[0].x"]);
    b.edit(
        &text,
        &full_but(|c| {
            c.test.clear();
            c.constraint.clear();
        }),
    );
    let after = b.text();
    assert!(after.contains("test = []\n"), "{after}");
    assert!(after.contains("constraint = []\n"), "{after}");
}

const DEFAULTS: &str = r#"v = 1

defaultMode = "ask"
gateRetries = 2
escalation = "ask"
reviewMinimum = "auto"

criteria = ""

testFiles = []
checkConfig = []
criticalPaths = []

install = ""
copyIgnored = []

test = []
constraint = []
"#;

const FULL_NEW: &str = r#"v = 1

defaultMode = "ask"
gateRetries = 2
escalation = "ask"
reviewMinimum = "auto"

criteria = """
The result does what I asked.
"""

testFiles = ["tests/**", "**/*_test.go"]
checkConfig = ["jest.config.*", ".github/workflows/**"]
criticalPaths = ["src/auth/**"]

install = "pnpm install --frozen-lockfile"
copyIgnored = [".env"]

[[test]]
name = "unit tests"
command = "pnpm test"
folder = "."
timeoutMinutes = 10

[[constraint]]
name = "types"
command = "pnpm tsc --noEmit"
folder = "."
timeoutMinutes = 10
"#;

/// T-O1-46, 47 (W6, C2, Z12, Z27, O1-Q8): a new file's golden bytes, also for a `set` of the defaults, which writes nothing the second time.
#[test]
fn t46_new_file() {
    let b = B::new("t46");
    for (config, golden) in [(ProjectConfig::default(), DEFAULTS), (full(), FULL_NEW)] {
        assert_eq!(b.set(None, &config).expect("set"), sha(golden.as_bytes()));
        assert_eq!(b.text(), golden);
        assert_eq!(b.get().status.unknown_keys, Vec::<String>::new());
        assert_eq!(b.get().config.as_ref(), Some(&config));
        assert_eq!(b.st_json()["text"], golden);
        assert_eq!(b.told().len(), 1);
        let before = b.files();
        b.set_ok(&config);
        assert_eq!(b.files(), before);
        assert_eq!(b.told(), []);
        b.remove();
        b.ack();
        b.clear();
    }
    let one_line = ProjectConfig {
        criteria: "Tests pass.".to_owned(),
        ..ProjectConfig::default()
    };
    let text = private::new_file(&one_line);
    assert!(text.contains("\ncriteria = \"Tests pass.\"\n"), "{text}");
}

/// T-O1-70 (W2, W5, C6): TOML syntax in values stays text, on a new file and an existing one.
#[test]
fn t70_no_injection() {
    let b = B::new("t70");
    let broken = full_but(|c| c.test[0].command = "pnpm test\" \n[[test]]\nname = \"x".to_owned());
    assert_eq!(refused(&b, &broken).as_deref(), Some("test[0].command"));
    let commands = [
        "a\" = 1 # ",
        "'''",
        "\"\"\"",
        "\\u0000x",
        "] [x]",
        "# not a comment",
        "\\",
        "a\\",
    ];
    let criteria = [
        "\"\"\"\n'''\n\\\n[[test]]\nv = 2\n",
        "\n\nx",
        "\"\"\"\"",
        "a\\\nb",
        "x\"\"\"\"\"\n",
        "\"",
    ];
    for fresh in [true, false] {
        if fresh {
            assert_eq!(b.names(), Vec::<String>::new());
        } else {
            b.put(noted());
            b.ack();
        }
        for command in commands {
            for criteria in criteria {
                let config = full_but(|c| {
                    c.test[0].command = command.to_owned();
                    c.install = command.to_owned();
                    c.test[0].name = command.trim().to_owned();
                    c.criteria = criteria.to_owned();
                    c.test_files = strings(&["#x", "'''", "a\"b", "= 1"]);
                });
                b.set_ok(&config);
                let got = b.get();
                assert_eq!(got.config.as_ref(), Some(&config), "{}", b.text());
                let unknown = got.status.unknown_keys;
                let want: &[&str] = if fresh { &[] } else { &["extra", "futureKnob"] };
                assert!(
                    unknown
                        .iter()
                        .all(|k| k == "test[0].retries" || want.contains(&k.as_str())),
                    "{unknown:?}"
                );
            }
        }
    }
    for glob in ["a\"]", "#x", "a\\\"b"] {
        let config = full_but(|c| c.critical_paths = strings(&[glob]));
        match b.set(b.hash().as_deref(), &config) {
            Ok(_) => assert_eq!(b.get().config, Some(config)),
            Err(e) => assert!(format!("{e}").contains("criticalPaths[0]"), "{e:?}"),
        }
    }
    assert_eq!(b.get().status.state, S::Ok);
}
