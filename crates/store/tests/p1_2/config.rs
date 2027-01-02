//! `config.toml` (T-P1.2-47 config part, 53 to 60, 117; A9, C1 to C4, S7, S12, S13, S35, S43).

use std::time::Duration;

use svapna_store::{
    ConfigValue, ConfigWarning, DEFAULT_LAYER1_RETRIES, DEFAULT_SHELL_MAX_TIMEOUT_SECONDS,
    DEFAULT_SHELL_TIMEOUT_SECONDS, DEFAULT_WAKE_MODEL, LoadedConfig, SetConfigError, load_config,
};

use super::support::{TempDir, capture, hold, logged, read, read_str, write};

fn load(text: &str) -> LoadedConfig {
    let dir = TempDir::new("cfg");
    let p = dir.join("config.toml");
    write(&p, text);
    load_config(&p)
}

fn keys(c: &LoadedConfig) -> Vec<String> {
    c.warnings
        .iter()
        .filter_map(|w| w.key().map(str::to_owned))
        .collect()
}

/// T-P1.2-53: a missing file gives every default, no warning, and is not created (A9, C1, C2).
#[test]
fn t53_missing_config_defaults() {
    let dir = TempDir::new("t53");
    let p = dir.join("config.toml");
    let c = load_config(&p);
    assert_eq!(c.warnings, vec![]);
    assert_eq!(c.config.wake_model(), "gemini-helium");
    assert_eq!(c.config.model_for("unset_role"), "gemini-helium");
    assert_eq!(DEFAULT_WAKE_MODEL, "gemini-helium");
    assert_eq!(c.config.layer1_retries(), 2);
    assert_eq!(DEFAULT_LAYER1_RETRIES, 2);
    assert!(c.config.resume_after_restart());
    assert_eq!(c.config.shell_timeout_seconds(), 120);
    assert_eq!(DEFAULT_SHELL_TIMEOUT_SECONDS, 120);
    assert_eq!(c.config.shell_max_timeout_seconds(), 600);
    assert_eq!(DEFAULT_SHELL_MAX_TIMEOUT_SECONDS, 600);
    assert!(!p.exists(), "config.toml created");
}

/// T-P1.2-54: valid and boundary values apply, any role name works, an unset role falls back to `models.wake` (C2, S12).
#[test]
fn t54_valid_values_and_roles() {
    let c = load(
        "[models]\nwake = \"w-1\"\nreviewer = \"m-x\"\nanything_at_all = \"z\"\n\
         [agent]\nlayer1_retries = 10\n[tasks]\nresume_after_restart = false\n\
         [shell]\ntimeout_seconds = 600\nmax_timeout_seconds = 3600\n",
    );
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert_eq!(c.config.model_for("reviewer"), "m-x");
    assert_eq!(c.config.model_for("anything_at_all"), "z");
    assert_eq!(c.config.model_for("unset_role"), "w-1");
    assert_eq!(c.config.layer1_retries(), 10);
    assert!(!c.config.resume_after_restart());
    assert_eq!(c.config.shell_timeout_seconds(), 600);
    assert_eq!(c.config.shell_max_timeout_seconds(), 3600);
    let low = load(
        "[agent]\nlayer1_retries = 0\n[shell]\ntimeout_seconds = 1\nmax_timeout_seconds = 1\n",
    );
    assert!(low.warnings.is_empty(), "{:?}", low.warnings);
    assert_eq!(low.config.layer1_retries(), 0);
    assert_eq!(low.config.shell_timeout_seconds(), 1);
}

/// T-P1.2-54: a config naming the old default wake model keeps it, with no warning; unset roles follow it (C2, S12).
#[test]
fn t54_old_default_wake_model_is_kept() {
    let c = load("[models]\nwake = \"gemini-4-hydrogen\"\n");
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert_eq!(c.config.wake_model(), "gemini-4-hydrogen");
    assert_eq!(c.config.model_for("unset_role"), "gemini-4-hydrogen");
}

/// T-P1.2-55: an invalid value falls back with a warning naming the key; other keys still apply (A9, C3, S12, S35).
#[test]
fn t55_invalid_values_fall_back() {
    let cases = [
        ("[agent]\nlayer1_retries = \"two\"", "agent.layer1_retries"),
        ("[agent]\nlayer1_retries = -1", "agent.layer1_retries"),
        ("[agent]\nlayer1_retries = 11", "agent.layer1_retries"),
        (
            "[tasks]\nresume_after_restart = \"yes\"",
            "tasks.resume_after_restart",
        ),
        ("[shell]\ntimeout_seconds = 12.5", "shell.timeout_seconds"),
        ("[shell]\ntimeout_seconds = 0", "shell.timeout_seconds"),
        ("[shell]\ntimeout_seconds = 601", "shell.timeout_seconds"),
        (
            "[shell]\nmax_timeout_seconds = 0",
            "shell.max_timeout_seconds",
        ),
        (
            "[shell]\nmax_timeout_seconds = 3601",
            "shell.max_timeout_seconds",
        ),
        ("[models]\nwake = 5", "models.wake"),
        ("[models]\nwake = \"\"", "models.wake"),
        ("[models]\nreviewer = \"\"", "models.reviewer"),
        ("models = \"flat\"", "models"),
    ];
    for (bad, key) in cases {
        let valid = if key.starts_with("agent") {
            "[tasks]\nresume_after_restart = false\n"
        } else {
            "[agent]\nlayer1_retries = 7\n"
        };
        let dir = TempDir::new("t55");
        let p = dir.join("config.toml");
        // The bad line first, so a root-level key stays at the root.
        write(&p, format!("{bad}\n{valid}"));
        let (c, events) = capture(|| load_config(&p));
        assert_eq!(keys(&c), vec![key.to_owned()], "{bad}");
        assert!(
            logged(&events, &[key]),
            "{bad}: no diagnostics naming {key}: {events:?}"
        );
        match key {
            "agent.layer1_retries" => {
                assert_eq!(c.config.layer1_retries(), DEFAULT_LAYER1_RETRIES);
                assert!(!c.config.resume_after_restart(), "{bad}: other key lost");
            }
            "tasks.resume_after_restart" => assert!(c.config.resume_after_restart()),
            "shell.timeout_seconds" => assert_eq!(c.config.shell_timeout_seconds(), 120),
            "shell.max_timeout_seconds" => {
                assert_eq!(c.config.shell_max_timeout_seconds(), 600);
            }
            "models.reviewer" => {
                assert_eq!(c.config.model_for("reviewer"), "gemini-helium");
            }
            _ => assert_eq!(c.config.wake_model(), "gemini-helium", "{bad}"),
        }
        if !key.starts_with("agent") {
            assert_eq!(c.config.layer1_retries(), 7, "{bad}: other key lost");
        }
    }
}

/// T-P1.2-57: unknown keys are kept silently, also through a svapna write (C3, C4, S12).
#[test]
fn t57_unknown_keys_silent_and_kept() {
    let dir = TempDir::new("t57");
    let p = dir.join("config.toml");
    let text =
        "zzz = \"x\"\n[agent]\nfuture_knob = true\nlayer1_retries = 1\n[experimental]\nfoo = 1\n";
    write(&p, text);
    let c = load_config(&p);
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert_eq!(c.config.layer1_retries(), 1);
    svapna_store::set_config_value(&p, "agent.layer1_retries", &ConfigValue::Integer(4))
        .expect("set");
    let after = read_str(&p);
    for line in [
        "zzz = \"x\"",
        "future_knob = true",
        "[experimental]",
        "foo = 1",
    ] {
        assert!(after.contains(line), "lost {line}: {after}");
    }
    assert!(after.contains("layer1_retries = 4"), "{after}");
}

/// T-P1.2-58: "set config value" keeps comments, order, unknown keys, spacing, quoting and CRLF; only the value changes (A9, C4, S13, R5).
#[test]
fn t58_set_keeps_everything_else() {
    let dir = TempDir::new("t58");
    let p = dir.join("config.toml");
    let lines = [
        "# svapna config, by hand",
        "",
        "[shell]",
        "max_timeout_seconds   =   900   # my max",
        "timeout_seconds = 60",
        "",
        "[unknown_table]",
        "x = 'single'",
        "y = \"double\"",
        "",
        "# retries below",
        "[agent]",
        "layer1_retries = 2 # inline",
        "[models]",
        "wake = 'my-model'",
    ];
    let original = format!("{}\r\n", lines.join("\r\n"));
    write(&p, &original);
    svapna_store::set_config_value(&p, "agent.layer1_retries", &ConfigValue::Integer(5))
        .expect("set");
    let after = read_str(&p);
    let want = original.replace("layer1_retries = 2 # inline", "layer1_retries = 5 # inline");
    assert_eq!(after, want, "more than the value changed");
    let leftovers: Vec<_> = super::support::names(&dir.path)
        .into_iter()
        .filter(|n| n != "config.toml")
        .collect();
    assert!(leftovers.is_empty(), "temp files left: {leftovers:?}");
}

/// T-P1.2-59 (store level): a loaded config does not change with the file; a new load sees the change (C1).
#[test]
fn t59_loaded_config_is_a_snapshot() {
    let dir = TempDir::new("t59");
    let p = dir.join("config.toml");
    write(&p, "[agent]\nlayer1_retries = 3\n");
    let first = load_config(&p);
    write(&p, "[agent]\nlayer1_retries = 4\n");
    assert_eq!(first.config.layer1_retries(), 3);
    assert_eq!(load_config(&p).config.layer1_retries(), 4);
}

/// T-P1.2-60: a BOM is kept; syntax errors or duplicate keys give defaults and one warning; over-max timeouts clamp (S12, S35).
#[test]
fn t60_config_oddities() {
    // (a) BOM.
    let dir = TempDir::new("t60a");
    let p = dir.join("config.toml");
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend_from_slice(b"[agent]\nlayer1_retries = 6\n");
    write(&p, &bytes);
    let c = load_config(&p);
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert_eq!(c.config.layer1_retries(), 6);
    svapna_store::set_config_value(&p, "agent.layer1_retries", &ConfigValue::Integer(1))
        .expect("set");
    let after = read(&p);
    assert!(after.starts_with(b"\xEF\xBB\xBF"), "BOM dropped");
    assert!(String::from_utf8_lossy(&after).contains("layer1_retries = 1"));

    // (b), (c) syntax error and duplicate key.
    for text in [
        "[agent]\nlayer1_retries = 5\n[models]\nwake = \"unclosed\n",
        "[agent]\nlayer1_retries = 5\nlayer1_retries = 6\n",
    ] {
        let c = load(text);
        assert_eq!(c.warnings, vec![ConfigWarning::Unreadable], "{text}");
        assert_eq!(c.config.layer1_retries(), 2, "{text}: a value was applied");
    }

    // (d) timeout above max; (e) default timeout above a low max.
    let c = load("[shell]\ntimeout_seconds = 500\nmax_timeout_seconds = 300\n");
    assert_eq!(c.config.shell_timeout_seconds(), 300);
    assert_eq!(c.config.shell_max_timeout_seconds(), 300);
    assert_eq!(keys(&c), vec!["shell.timeout_seconds".to_owned()]);
    let c = load("[shell]\nmax_timeout_seconds = 60\n");
    assert_eq!(c.config.shell_timeout_seconds(), 60);
    assert_eq!(keys(&c), vec!["shell.timeout_seconds".to_owned()]);
    assert!(matches!(c.warnings[0], ConfigWarning::Clamped { .. }));
}

/// T-P1.2-47 (config part): locked past 2 s means all defaults and one "unreadable" warning; 1 s is retried through (S12, R6).
#[test]
fn t47_locked_config() {
    let dir = TempDir::new("t47c");
    let p = dir.join("config.toml");
    write(&p, "[agent]\nlayer1_retries = 9\n");
    let h = hold(&p, 0, Duration::from_millis(1000));
    let c = load_config(&p);
    h.join().expect("lock");
    assert_eq!(c.config.layer1_retries(), 9);
    assert_eq!(c.warnings, vec![]);
    let h = hold(&p, 0, Duration::from_secs(4));
    let start = std::time::Instant::now();
    let c = load_config(&p);
    let took = start.elapsed();
    h.join().expect("lock");
    assert_eq!(c.warnings, vec![ConfigWarning::Unreadable]);
    assert_eq!(c.config.layer1_retries(), 2);
    assert!(
        took >= Duration::from_millis(1900),
        "gave up after {took:?}"
    );
}

/// T-P1.2-117: "set config value" re-reads before writing, creates a missing file, rejects bad values, and places new keys (S13, S35, C1).
#[test]
fn t117_set_config_value_rules() {
    let dir = TempDir::new("t117");
    let p = dir.join("config.toml");
    write(&p, "[shell]\ntimeout_seconds = 100\n");
    let _loaded = load_config(&p);
    // The user edits the file after svapna loaded it.
    write(&p, "# user comment\n[shell]\ntimeout_seconds = 90\n");
    svapna_store::set_config_value(&p, "agent.layer1_retries", &ConfigValue::Integer(3))
        .expect("set");
    let after = read_str(&p);
    assert!(
        after.starts_with("# user comment\n[shell]\ntimeout_seconds = 90\n"),
        "{after}"
    );
    assert!(
        after.trim_end().ends_with("[agent]\nlayer1_retries = 3"),
        "new table not at the end: {after}"
    );

    // A new key goes after the last key of its existing table.
    write(
        &p,
        "[shell]\ntimeout_seconds = 90\n\n[models]\nwake = \"w\"\n",
    );
    svapna_store::set_config_value(&p, "shell.max_timeout_seconds", &ConfigValue::Integer(700))
        .expect("set");
    let after = read_str(&p);
    let shell = after.find("timeout_seconds = 90").expect("shell key");
    let added = after.find("max_timeout_seconds = 700").expect("added key");
    let models = after.find("[models]").expect("models");
    assert!(
        shell < added && added < models,
        "new key not at the end of [shell]: {after}"
    );

    // Bad values: typed errors, file unchanged.
    let before = read(&p);
    let bad: [(&str, ConfigValue); 5] = [
        ("agent.layer1_retries", ConfigValue::Integer(11)),
        ("shell.timeout_seconds", ConfigValue::Integer(0)),
        (
            "agent.layer1_retries",
            ConfigValue::String("two".to_owned()),
        ),
        ("models.wake", ConfigValue::String(String::new())),
        ("tasks.resume_after_restart", ConfigValue::Integer(1)),
    ];
    for (key, value) in &bad {
        let e = svapna_store::set_config_value(&p, key, value).expect_err(key);
        assert!(
            matches!(
                e,
                SetConfigError::OutOfRange { .. } | SetConfigError::WrongType { .. }
            ),
            "{key}: {e:?}"
        );
    }
    assert_eq!(read(&p), before, "a refused value changed the file");

    // No file: created with only that key.
    let p2 = dir.join("sub").join("config.toml");
    std::fs::create_dir_all(dir.join("sub")).expect("dir");
    svapna_store::set_config_value(&p2, "models.reviewer", &ConfigValue::String("r".to_owned()))
        .expect("create");
    let created = read_str(&p2);
    assert_eq!(created.trim(), "[models]\nreviewer = \"r\"", "{created}");
}

/// T-B5-10 (b5 BM2): a model's own line for the history; a bad line is named and left out, and the others count.
#[test]
fn b5_t10_a_history_for_each_model() {
    let lines = |general: &str, own: &str| {
        load(&format!(
            "[context.budget_tokens]\n{general}\n[context.history_tokens]\n{own}\n"
        ))
    };
    let own = |c: &LoadedConfig| -> Vec<(String, u64)> {
        let all = c.config.history_tokens().iter();
        all.map(|(model, tokens)| (model.clone(), *tokens))
            .collect()
    };
    let of = |model: &str, tokens: u64| (model.to_owned(), tokens);

    let none = load("");
    assert!(own(&none).is_empty() && !none.config.is_history_set());
    assert_eq!(none.config.context_budgets().history, 200_000);

    let both = lines("history = 90000", "\"claude-opus-5-6\" = 400000");
    assert!(both.warnings.is_empty(), "{:?}", both.warnings);
    assert!(both.config.is_history_set());
    assert_eq!(both.config.context_budgets().history, 90_000);
    assert_eq!(own(&both), [of("claude-opus-5-6", 400_000)]);

    for tokens in [16_000, 2_000_000] {
        let c = lines("", &format!("unlisted = {tokens}"));
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        assert_eq!(own(&c), [of("unlisted", tokens)]);
    }
    for bad in ["15999", "2000001", "-1", "1.5", "\"x\""] {
        for (general, history) in [("history = 90000", 90_000), ("", 200_000)] {
            let c = lines(general, &format!("m-1 = {bad}"));
            assert_eq!(keys(&c), ["context.history_tokens.\"m-1\""], "{bad}");
            assert!(own(&c).is_empty(), "{bad}");
            assert_eq!(c.config.context_budgets().history, history, "{bad}");
        }
    }
    let mixed = lines("", "a = 5\nb = 50000\nc = true");
    let named = ["a", "c"].map(|model| format!("context.history_tokens.\"{model}\""));
    assert_eq!(keys(&mixed), named);
    assert_eq!(own(&mixed), [of("b", 50_000)]);

    let flat = load("[context]\nhistory_tokens = 5\n");
    assert_eq!(keys(&flat), ["context.history_tokens"]);
    assert!(own(&flat).is_empty());
}
