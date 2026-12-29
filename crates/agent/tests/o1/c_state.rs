//! The state against the recorded file (H2 to H4, H7): T-O1-06, 33, 35 to 40, 85, 92 and 94.

use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_agent::{ProjectConfigCause as C, ProjectConfigError as E};
use svapna_protocol::{ConfigProblemKind as K, ProjectConfig, ProjectConfigState as S};

use crate::h::*;

/// T-O1-06 (C9, H1, H4, P1, P4, I1): no file gives the defaults, `ok`, and no file is made.
#[test]
fn t06_no_file() {
    let b = B::new("t06");
    let got = b.get();
    assert_eq!(got.config, Some(ProjectConfig::default()));
    let json = serde_json::to_value(&got.status).expect("json");
    assert_eq!(
        json,
        json!({
            "projectId": P,
            "state": "ok",
            "exists": false,
            "hash": null,
            "file": b.cfg().to_str().expect("utf-8"),
            "unknownKeys": [],
        })
    );
    let view = b.view();
    assert_eq!(view.current, Some(ProjectConfig::default()));
    assert_eq!(view.acknowledged, None);
    assert_eq!(b.names(), Vec::<String>::new());
    assert_eq!(b.told(), []);
}

/// T-O1-33 (H6, H4): an edit that changes no value is held with no changes.
#[test]
fn t33_edits_without_a_value() {
    let b = B::new("t33");
    let spaced = noted().replace("what I asked.\r\n\"\"\"", "what I asked.  \r\n \r\n\"\"\"");
    let criteria = noted().replace(
        "\"\"\"\r\nThe result does what I asked.\r\n\"\"\"",
        "\"The result does what I asked.\\r\\n\"",
    );
    let edits = [
        ("comment", noted().replace("# the install", "# installs")),
        ("blank line", noted().replace("# the end", "\r\n# the end")),
        (
            "unknown key",
            noted().replace("futureKnob = 3", "futureKnob = 4"),
        ),
        ("unknown check key", noted().replace("retries = 1\r\n", "")),
        ("LF", noted().replace("\r\n", "\n")),
        ("no BOM", noted().trim_start_matches('\u{feff}').to_owned()),
        ("criteria's line breaks", criteria),
        ("criteria's end", spaced),
        (
            "glob order",
            noted().replace(
                "checkConfig = [\"jest.config.*\", \".github/workflows/**\"]",
                "checkConfig = [\".github/workflows/**\", \"jest.config.*\"]",
            ),
        ),
        (
            "a default written out",
            noted().replace("--noEmit\"", "--noEmit\"\r\nfolder = \".\""),
        ),
    ];
    for (what, text) in edits {
        assert_ne!(text, noted(), "{what}");
        assert_eq!(b.changes(&noted(), &text), [], "{what}");
        let status = b.get().status;
        assert_eq!(status.hash, Some(sha(text.as_bytes())), "{what}");
    }
}

/// T-O1-36 (H4, P2.4 R5): `unreadable` wins, and a fixed file is `ok` only with the recorded bytes.
#[test]
fn t36_unreadable_wins() {
    let b = B::new("t36");
    b.put("v = = 1");
    assert_eq!(b.get().status.state, S::Unreadable, "nothing recorded");
    b.put(SMALL);
    b.ack();
    b.put(SMALL.replace("gateRetries = 3", "gateRetries = 11"));
    let status = b.get().status;
    assert_eq!(status.state, S::Unreadable);
    assert_eq!(
        status.problem,
        Some(problem(K::InvalidValue, Some("gateRetries")))
    );
    assert_eq!(status.changes, None);
    b.put(SMALL);
    let status = b.get().status;
    assert_eq!((status.state, status.problem), (S::Ok, None));
    b.put(format!("{SMALL}# a comment\n"));
    let status = b.get().status;
    assert_eq!(status.state, S::ChangedOutside);
    assert_eq!(status.changes, Some(Vec::new()));
}

/// ST for `text` with one key set, or removed with `None`.
fn with(text: &str, key: &str, value: Option<Value>) -> Vec<u8> {
    let mut state = state_of(text);
    let map = state.as_object_mut().expect("an object");
    match value {
        Some(v) => map.insert(key.to_owned(), v),
        None => map.remove(key),
    };
    state.to_string().into_bytes()
}

/// ST for `text` padded with spaces to exactly `len` bytes.
fn state_padded(text: &str, len: usize) -> Vec<u8> {
    let mut bytes = state_of(text).to_string().into_bytes();
    bytes.resize(len, b' ');
    bytes
}

/// T-O1-37 (H2, Z6, Z23, P2.4 R6): a state file svapna didn't write counts as nothing recorded.
#[test]
fn t37_states_not_counted() {
    let mut b = B::new("t37");
    let mut upper = state_of(FULL);
    upper["hash"] = json!(sha(FULL.as_bytes()).to_uppercase());
    let rows: Vec<(&str, Option<Vec<u8>>)> = vec![
        ("missing", None),
        ("not JSON", Some(b"v = 1".to_vec())),
        ("empty", Some(Vec::new())),
        ("null", Some(b"null".to_vec())),
        ("v 2", Some(with(FULL, "v", Some(json!(2))))),
        ("v text", Some(with(FULL, "v", Some(json!("1"))))),
        ("no v", Some(with(FULL, "v", None))),
        ("v float", Some(with(FULL, "v", Some(json!(1.0))))),
        ("null hash", Some(with(FULL, "hash", Some(Value::Null)))),
        ("null text", Some(with(FULL, "text", Some(Value::Null)))),
        (
            "another text",
            Some(with(
                FULL,
                "text",
                Some(json!(FULL.replace("v = 1", "v =  1"))),
            )),
        ),
        ("uppercase hash", Some(upper.to_string().into_bytes())),
        ("no at", Some(with(FULL, "at", None))),
        ("at 5", Some(with(FULL, "at", Some(json!(5))))),
        ("at null", Some(with(FULL, "at", Some(Value::Null)))),
        (
            "a text over 1 MiB",
            Some(state_of(&padded(FULL, MIB + 1)).to_string().into_bytes()),
        ),
        (
            "bad TOML",
            Some(state_of("v = = 1").to_string().into_bytes()),
        ),
        (
            "a bad value",
            Some(
                state_of("v = 1\ngateRetries = 11\n")
                    .to_string()
                    .into_bytes(),
            ),
        ),
        (
            "a text without v",
            Some(state_of("gateRetries = 3\n").to_string().into_bytes()),
        ),
        ("over 3 MiB", Some(state_padded(FULL, 3 * MIB + 1))),
    ];
    let first = {
        let b = B::new("t37-first");
        b.put(FULL);
        b.get().status.changes.expect("changes")
    };
    for (what, bytes) in rows {
        for exists in [true, false] {
            let _ = std::fs::remove_file(b.st());
            let _ = std::fs::remove_file(b.cfg());
            if let Some(bytes) = &bytes {
                b.put_state(bytes);
            }
            if exists {
                b.put(FULL);
            }
            b.restart();
            let status = b.get().status;
            assert_eq!(status.exists, exists, "{what}");
            if exists {
                assert_eq!(status.state, S::ChangedOutside, "{what}");
                assert_eq!(status.changes.as_ref(), Some(&first), "{what}");
            } else {
                assert_eq!(status.state, S::Ok, "{what}");
            }
            assert_eq!(b.view().acknowledged, None, "{what}");
        }
    }
}

/// T-O1-94 (H2, H4, C8): a folder at the state file's path is not nothing recorded: `unreadable` until it goes.
#[test]
fn t94_a_folder_as_the_state_file() {
    for text in [None, Some(FULL)] {
        let b = B::new("t94-dir");
        if let Some(text) = text {
            b.put(text);
        }
        std::fs::create_dir(b.st()).expect("a folder in its place");
        let status = b.get().status;
        assert_eq!(status.state, S::Unreadable);
        assert_eq!(status.problem, Some(problem(K::Io, None)));
        assert_eq!(status.exists, text.is_some());
        assert_eq!(b.view().acknowledged, None);
        assert_eq!(b.told(), [(C::Read, S::Unreadable)]);
        std::fs::remove_dir(b.st()).expect("remove the folder");
        let want = text.map_or(S::Ok, |_| S::ChangedOutside);
        assert_eq!(b.view().state, want, "nothing recorded now");
        assert_eq!(b.told(), [(C::Read, want)]);
    }
}

/// T-O1-37 (H2, Z23, AGY-O1-P1): state files svapna could have written count, up to 3 MiB.
#[test]
fn t37_states_counted() {
    let mut b = B::new("t37-ok");
    let escaped: String = FULL
        .chars()
        .map(|c| format!("\\u{:04x}", u32::from(c)))
        .collect();
    let escaped = format!(
        "{{\"v\":1,\"hash\":\"{}\",\"text\":\"{escaped}\",\"at\":\"x\"}}",
        sha(FULL.as_bytes())
    );
    for (what, bytes) in [
        ("as written", state_of(FULL).to_string().into_bytes()),
        ("at", with(FULL, "at", Some(json!("not a time")))),
        ("an extra key", with(FULL, "note", Some(json!(1)))),
        ("escapes", escaped.into_bytes()),
        ("2.5 MiB", state_padded(FULL, 5 * MIB / 2)),
        ("3 MiB", state_padded(FULL, 3 * MIB)),
    ] {
        b.put(FULL);
        b.put_state(bytes);
        b.restart();
        assert_eq!(b.get().status.state, S::Ok, "{what}");
        assert_eq!(b.view().acknowledged, Some(full()), "{what}");
        assert_eq!(b.told(), [], "{what}");
    }
}

/// T-O1-38 (H2, AGY-O1-P1, W2): a config near 1 MiB whose state file is over 2 MiB is `ok` after a restart.
#[test]
fn t38_large_state() {
    let mut b = B::new("t38");
    let head = "v = 1\ngateRetries = 1\n#";
    let text = format!("{head}{}\n", "\"\\".repeat((MIB - 64) / 2));
    b.put(&text);
    b.ack();
    let config = ProjectConfig {
        gate_retries: 4,
        ..ProjectConfig::default()
    };
    b.set_ok(&config);
    let len = std::fs::metadata(b.st()).expect("state file").len();
    let mib = MIB as u64;
    assert!(len > 2 * mib && len < 3 * mib, "{len}");
    b.restart();
    let view = b.view();
    assert_eq!(view.state, S::Ok);
    assert_eq!(view.current, Some(config));
    assert_eq!(view.acknowledged, view.current);
    assert_eq!(b.told(), []);
}

/// T-O1-39 (H2, H4): the state file is read once; a rewritten one counts after a restart, the accepted same-user risk.
#[test]
fn t39_state_read_once() {
    let mut b = B::acked("t39", SMALL);
    b.put(FULL);
    assert_eq!(b.get().status.state, S::ChangedOutside);
    b.seed_state(FULL);
    assert_eq!(b.get().status.state, S::ChangedOutside);
    b.restart();
    assert_eq!(b.get().status.state, S::Ok);
}

/// T-O1-40 (H3, P1): which outside edits a `view` sees, and that `get` sees them all.
#[test]
fn t40_rereads() {
    let b = B::acked("t40", FULL);
    b.view();
    b.put(format!("{FULL}# more\n"));
    assert_eq!(b.view().state, S::ChangedOutside);
    assert_eq!(b.told(), [(C::Read, S::ChangedOutside)]);
    assert_eq!(b.view().state, S::ChangedOutside);
    assert_eq!(b.told(), [], "told once");

    let b = B::acked("t40-time", FULL);
    b.view();
    let edited = FULL.replace("gateRetries = 2", "gateRetries = 3");
    b.put(&edited);
    b.touch(SystemTime::now() + Duration::from_secs(60));
    assert_eq!(b.view().state, S::ChangedOutside, "another time");

    let b = B::acked("t40-unseen", FULL);
    b.view();
    b.put_unseen(&edited);
    let view = b.view();
    assert_eq!((view.state, view.hash), (S::Ok, Some(sha(FULL.as_bytes()))));
    assert_eq!(b.told(), []);
    let status = b.get().status;
    assert_eq!(status.state, S::ChangedOutside);
    assert_eq!(status.hash, Some(sha(edited.as_bytes())));
    assert_eq!(b.told(), [(C::Read, S::ChangedOutside)]);

    let b = B::acked("t40-broken", FULL);
    b.put(FULL.replace("gateRetries = 2", "gateRetries = x"));
    b.touch(SystemTime::now() + Duration::from_secs(60));
    assert_eq!(b.view().state, S::Unreadable);
    b.put_unseen(FULL);
    assert_eq!(b.view().state, S::Ok, "an unreadable file is read again");
}

/// T-O1-40 (H3): nothing watches the config's folder.
#[test]
fn t40_no_watcher() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml");
    assert!(!manifest.lines().any(|l| l.starts_with("notify")));
    let src = root.join("src");
    let mut files = vec![src.join("project_config.rs")];
    let folder = std::fs::read_dir(src.join("project_config")).expect("modules");
    files.extend(folder.flatten().map(|e| e.path()));
    assert!(files.len() > 3);
    for file in files {
        let text = std::fs::read_to_string(&file).expect("source");
        for word in ["notify::", "ReadDirectoryChanges", "FindFirstChange"] {
            assert!(!text.contains(word), "{} has {word}", file.display());
        }
    }
}

/// A `view`, as its state, hash, whether the file is there, and the two configs.
fn seen(
    b: &B,
) -> (
    S,
    Option<String>,
    bool,
    Option<ProjectConfig>,
    Option<ProjectConfig>,
) {
    let v = b.view();
    (v.state, v.hash, v.exists, v.current, v.acknowledged)
}

/// T-O1-35, 85 (H4, H6, H7, I1): `view` in every state.
#[test]
fn t85_view_in_every_state() {
    let def = Some(ProjectConfig::default());
    let hash = |text: &str| Some(sha(text.as_bytes()));
    let b = B::new("t85");
    assert_eq!(seen(&b), (S::Ok, None, false, def.clone(), None));
    let written = b.set_ok(&small());
    assert_eq!(
        seen(&b),
        (S::Ok, Some(written), true, Some(small()), Some(small()))
    );
    b.put(FULL);
    let held = S::ChangedOutside;
    assert_eq!(
        seen(&b),
        (held, hash(FULL), true, Some(full()), Some(small()))
    );
    b.remove();
    assert_eq!(seen(&b), (held, None, false, def.clone(), Some(small())));
    let broken = "v = 1\ncriteria = \"x";
    b.put(broken);
    assert_eq!(
        seen(&b),
        (S::Unreadable, hash(broken), true, None, Some(small()))
    );
    b.remove();
    b.ack();
    assert_eq!(seen(&b), (S::Ok, None, false, def, None));
    let b = B::new("t85-first");
    b.put(FULL);
    assert_eq!(seen(&b), (held, hash(FULL), true, Some(full()), None));
    b.put(broken);
    assert_eq!(seen(&b), (S::Unreadable, hash(broken), true, None, None));
}

/// T-O1-92 (H2, H3, Z8, C9): each state across a restart, and what the first load tells.
#[test]
fn t92_restarts() {
    let mut b = B::new("t92");
    b.restart();
    assert_eq!((b.view().state, b.view().exists), (S::Ok, false));
    assert_eq!(b.told(), []);
    b.set_ok(&small());
    b.restart();
    assert_eq!(b.view().state, S::Ok);
    assert_eq!(b.told(), []);
    b.put(FULL);
    b.restart();
    let changes = b.get().status.changes;
    assert!(changes.as_ref().is_some_and(|c| !c.is_empty()));
    assert_eq!(b.told(), [(C::Read, S::ChangedOutside)]);
    b.restart();
    assert_eq!(b.get().status.changes, changes, "still held");
    assert_eq!(b.told(), [(C::Read, S::ChangedOutside)]);
    b.put("v = = 1");
    b.restart();
    assert_eq!(b.view().state, S::Unreadable);
    assert_eq!(b.told(), [(C::Read, S::Unreadable)]);
    b.remove();
    b.ack();
    b.restart();
    assert_eq!((b.view().state, b.view().exists), (S::Ok, false));
    assert_eq!(b.told(), []);
}

/// What the config file is like while its state file, recorded for SMALL, can't be opened.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cfg {
    Recorded,
    Changed,
    Deleted,
}

/// T-O1-94: one row: every call while ST can't be opened, then the state once it opens.
fn unopened<F>(cfg: Cfg, kind: K, fault: impl FnOnce(&B) -> F) {
    let mut b = B::acked("t94", SMALL);
    match cfg {
        Cfg::Recorded => {}
        Cfg::Changed => b.put(FULL),
        Cfg::Deleted => b.remove(),
    }
    b.restart();
    let before = b.files();
    let names = b.names();
    let hash = b.hash();
    let exists = cfg != Cfg::Deleted;
    let fault = fault(&b);

    let got = b.get();
    assert_eq!(got.config, None, "{cfg:?}");
    assert_eq!(got.status.state, S::Unreadable, "{cfg:?}");
    assert_eq!(got.status.problem, Some(problem(kind, None)));
    assert_eq!((got.status.exists, &got.status.hash), (exists, &hash));
    assert_eq!(got.status.changes, None);
    assert_eq!(b.told(), [(C::Read, S::Unreadable)], "{cfg:?}");
    let view = b.view();
    assert_eq!((view.state, view.exists), (S::Unreadable, exists));
    assert_eq!(view.hash, hash);
    assert_eq!((view.current, view.acknowledged), (None, None));
    assert_eq!(b.book.known_not_ok(), [got.status]);
    let set = b.set(hash.as_deref(), &full());
    assert!(matches!(set, Err(E::Unreadable)), "{cfg:?}: {set:?}");
    let ack = b.book.acknowledge(&b.p, hash.as_deref());
    assert!(matches!(ack, Err(E::Unreadable)), "{cfg:?}: {ack:?}");
    assert_eq!(b.told(), [], "told once");
    assert_eq!(kept(&b.cfg()), before.0);
    assert_eq!(b.names(), names);

    drop(fault);
    assert_eq!(b.files(), before, "nothing was written");
    let want = match cfg {
        Cfg::Recorded => S::Ok,
        Cfg::Changed | Cfg::Deleted => S::ChangedOutside,
    };
    let view = b.view();
    assert_eq!((view.state, view.exists, view.hash), (want, exists, hash));
    assert_eq!(view.acknowledged, Some(small()));
    assert_eq!(b.told(), [(C::Read, want)], "{cfg:?}");
    b.ack();
    b.set_ok(&full());
}

const CFGS: [Cfg; 3] = [Cfg::Recorded, Cfg::Changed, Cfg::Deleted];

/// T-O1-94 (H2, H4, P4, I1, O1-A3): a state file that can't be read for another reason is `io`.
#[test]
fn t94_denied() {
    for cfg in CFGS {
        unopened(cfg, K::Io, |b| Deny::new(&b.st(), &["(RD)"]));
    }
}

/// T-O1-94 (H2, H4, P4, I1, O1-A3): a state file still locked after 2 seconds is `locked`.
#[test]
fn t94_locked() {
    std::thread::scope(|s| {
        for cfg in CFGS {
            s.spawn(move || unopened(cfg, K::Locked, |b| hold(&b.st(), 0)));
        }
    });
}

/// T-O1-94 (C8, P4, P2): the config file's own problem is named first, also once the state file opens, and `set` still checks values first.
#[test]
fn t94_own_problem_first() {
    let mut b = B::acked("t94-both", SMALL);
    b.put("v = = 1");
    b.restart();
    let deny = Deny::new(&b.st(), &["(RD)"]);
    let problem_now = || b.get().status.problem;
    assert_eq!(problem_now(), Some(problem(K::Syntax, None)));
    b.put(SMALL);
    assert_eq!(problem_now(), Some(problem(K::Io, None)));
    let eleven = ProjectConfig {
        gate_retries: 11,
        ..small()
    };
    assert_eq!(refused(&b, &eleven).as_deref(), Some("gateRetries"));
    b.put("v = = 1");
    assert_eq!(problem_now(), Some(problem(K::Syntax, None)));
    drop(deny);
    assert_eq!(problem_now(), Some(problem(K::Syntax, None)));
    b.put(SMALL);
    assert_eq!(b.view().state, S::Ok);
}

/// T-O1-94 (H2): a state file already read is kept in memory, so one that can't be opened later changes nothing.
#[test]
fn t94_already_read() {
    let b = B::acked("t94-read", SMALL);
    let deny = Deny::new(&b.st(), &["(RD)"]);
    assert_eq!(b.get().status.state, S::Ok);
    assert_eq!(b.view().acknowledged, Some(small()));
    drop(deny);
    assert_eq!(b.told(), []);
}

/// T-O1-94 (H2, P1.2 R6): a lock let go within 2 seconds is waited out, and an `ok` first load tells nothing.
#[test]
fn t94_short_lock() {
    let mut b = B::acked("t94-short", SMALL);
    b.restart();
    let held = hold(&b.st(), 0);
    let view = std::thread::scope(|s| {
        let view = s.spawn(|| b.view());
        std::thread::sleep(Duration::from_millis(500));
        drop(held);
        view.join().expect("view")
    });
    assert_eq!(view.state, S::Ok);
    assert_eq!(view.acknowledged, Some(small()));
    assert_eq!(b.told(), []);
}
