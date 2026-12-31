//! Names of models set and taken out in one write, with the rest of config.toml as the user left it (T-C4-27, 28, 34).

use svapna_store::{ConfigValue, SetConfigError, load_config, set_config_values};

use crate::support::{TempDir, read, read_str, write};

fn name(name: &str) -> ConfigValue {
    ConfigValue::String(name.to_owned())
}

const PAIR: [&str; 2] = ["models.judgeLight", "models.judgeStrong"];

/// A file of the user's with comments, an odd order and names svapna doesn't know.
const MINE: &str = "# mine\n\
[shell]\n\
timeout_seconds = 90 # slow PC\n\
\n\
# who does what\n\
[models]\n\
# the strong one\n\
judgeStrong = \"gemini-4-hydrogen\"\n\
wake = \"gemini-helium\" # for chats\n\
somebody = \"else\"\n\
# the first one\n\
judgeLight = \"off\"\n\
# the end\n\
\n\
[dreams]\n\
nightly_tokens = 100000\n";

fn without(text: &str, lines: &[&str]) -> String {
    let mut text = text.to_owned();
    for line in lines {
        let line = format!("{line}\n");
        assert_eq!(text.matches(&line).count(), 1, "{line}");
        text = text.replace(&line, "");
    }
    text
}

const STRONG: &str = "judgeStrong = \"gemini-4-hydrogen\"";
const LIGHT: &str = "judgeLight = \"off\"";

/// Writes `before`, sets the values, and gives the file and whether it may still be read.
fn after(before: &str, values: &[(&str, ConfigValue)]) -> String {
    let dir = TempDir::new("c4names");
    let file = dir.join("config.toml");
    write(&file, before);
    set_config_values(&file, values).expect("the names");
    let loaded = load_config(&file);
    for (key, value) in values {
        let role = key.strip_prefix("models.").expect("a role");
        let now = loaded.config.role_model(role);
        match value {
            ConfigValue::String(want) => assert_eq!(now, Some(want.as_str()), "{key}"),
            _ => assert_eq!(now, None, "{key}"),
        }
    }
    read_str(&file)
}

#[test]
fn t27_names_are_taken_out_by_their_lines() {
    let none = PAIR.map(|key| (key, ConfigValue::Unset));
    let want = without(MINE, &[STRONG, LIGHT]);
    assert_eq!(after(MINE, &none), want);
    assert_eq!(after(&want, &none), want, "nothing to take out");
    let windows = MINE.replace('\n', "\r\n");
    assert_eq!(after(&windows, &none), want.replace('\n', "\r\n"));
    let marked = format!("\u{feff}{MINE}");
    assert_eq!(after(&marked, &none), format!("\u{feff}{want}"));
}

#[test]
fn t27_one_name_in_and_the_other_out() {
    let values = [(PAIR[0], ConfigValue::Unset), (PAIR[1], name("claude-x"))];
    let want = without(MINE, &[LIGHT]).replace("gemini-4-hydrogen", "claude-x");
    assert_eq!(after(MINE, &values), want);
    let dream = [
        ("models.dream", name("claude-sonnet-5-6")),
        ("models.dreamSkeptic", ConfigValue::Unset),
    ];
    let text = "[models]\ndreamSkeptic = \"gemini-helium\"\n# last\n";
    let got = after(text, &dream);
    assert!(got.contains("dream = \"claude-sonnet-5-6\""), "{got}");
    assert!(got.contains("# last"), "{got}");
    assert!(!got.contains("dreamSkeptic"), "{got}");
}

/// The other ways to write a table, and a last line without its end.
#[test]
fn t27_names_in_other_shapes() {
    let none = [(PAIR[0], ConfigValue::Unset)];
    for (text, want) in [
        ("[models]\njudgeLight = \"off\"", "[models]\n"),
        (
            "models.judgeLight = \"off\"\nmodels.wake = \"w\"\n",
            "models.wake = \"w\"\n",
        ),
        (
            "[models]\n\"judgeLight\" = 'off'\nwake = \"w\"\n",
            "[models]\nwake = \"w\"\n",
        ),
        (
            "[shell]\ntimeout_seconds = 90\n",
            "[shell]\ntimeout_seconds = 90\n",
        ),
        ("", ""),
    ] {
        assert_eq!(after(text, &none), want, "{text}");
    }
    let inline = after("models = { judgeLight = \"off\", wake = \"w\" }\n", &none);
    assert!(inline.contains("wake = \"w\""), "{inline}");
}

/// Both names of a pair or none: what stands in the way of one keeps the other as it was.
#[test]
fn t28_a_write_that_fails_changes_nothing() {
    let set = PAIR.map(|key| (key, name("gemini-helium")));
    let unset = PAIR.map(|key| (key, ConfigValue::Unset));
    let one_bad = [(PAIR[0], name("gemini-helium")), (PAIR[1], name("a/b"))];
    let not_a_model = [
        (PAIR[0], name("off")),
        ("shell.timeout_seconds", ConfigValue::Unset),
    ];
    let in_the_way = "[models]\njudgeLight = \"off\"\n[models.judgeStrong]\nx = 1\n";
    for (row, text, values) in [
        ("broken", "[models\njudgeLight = \"off\"\n", &set[..]),
        (
            "broken, taken out",
            "[models\njudgeLight = \"off\"\n",
            &unset[..],
        ),
        ("a table in the way", in_the_way, &set[..]),
        ("a table in the way of taking out", in_the_way, &unset[..]),
        ("no valid name", MINE, &one_bad[..]),
        ("no key of a model", MINE, &not_a_model[..]),
    ] {
        let dir = TempDir::new("c4names");
        let file = dir.join("config.toml");
        write(&file, text);
        let failed = set_config_values(&file, values);
        let error = failed.expect_err(row);
        assert!(!matches!(error, SetConfigError::Store(_)), "{row}: {error}");
        assert_eq!(read(&file), text.as_bytes(), "{row}");
    }
}
