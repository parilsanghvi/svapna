//! Refusals, no-ops and acknowledges (W3 to W6, P2, P3, H7): T-O1-42, 48 to 52 and 59 to 63.

use std::time::SystemTime;

use svapna_agent::{ProjectConfigCause as C, ProjectConfigError as E};
use svapna_protocol::{ChatMode, ConfigProblemKind as K, ProjectConfig, ProjectConfigState as S};

use crate::h::*;

/// T-O1-42 (H8, W2, P3, Z4): `set` and `acknowledge` hash the bytes, whatever the size and time say.
#[test]
fn t42_rereads_hash_the_bytes() {
    let edited = FULL.replace("gateRetries = 2", "gateRetries = 3");
    for acknowledge in [false, true] {
        let b = B::acked("t42", FULL);
        let h0 = b.hash();
        b.view();
        b.put_unseen(&edited);
        let before = b.files();
        let got = if acknowledge {
            b.book.acknowledge(&b.p, h0.as_deref())
        } else {
            b.set(h0.as_deref(), &small()).map(|_| ())
        };
        if acknowledge {
            assert!(matches!(got, Err(E::HashMismatch)), "{got:?}");
        } else {
            assert!(matches!(got, Err(E::Held)), "{got:?}");
        }
        assert_eq!(b.files(), before);
        assert_eq!(b.statuses()[0].hash, Some(sha(edited.as_bytes())));
        assert_eq!(b.told(), [(C::Read, S::ChangedOutside)]);
    }
}

/// T-O1-48 (W6, Z7, AGY-O1-P1): a `set` of the values as they are writes and tells nothing, with CRLF in `criteria` read as LF.
#[test]
fn t48_no_op() {
    let b = B::acked("t48", &noted());
    let before = b.files();
    let mut config = b.get().config.expect("values");
    assert_eq!(config, full());
    b.set_ok(&config);
    config.criteria = crlf(&config.criteria);
    b.set_ok(&config);
    assert_eq!(b.files(), before);
    assert_eq!(b.told(), []);
    let text =
        crlf("v = 1\n# kept\ncriteria = \"\"\"\none\ntwo\n\"\"\"\ngateRetries = 3 # three\n");
    b.put(&text);
    b.ack();
    b.clear();
    let before = b.files();
    let mut config = b.get().config.expect("values");
    assert_eq!(config.criteria, "one\ntwo\n");
    b.set_ok(&config);
    assert_eq!(b.files(), before);
    assert_eq!(b.told(), []);
    config.criteria = "one\nthree\n".to_owned();
    b.set_ok(&config);
    assert_eq!(b.text(), text.replace("two", "three"));
}

/// T-O1-49 (W5, P2, N2, O1-Q9): each broken rule is refused with its field, before anything is written.
#[test]
fn t49_values() {
    type Break = fn(&mut ProjectConfig);
    let b = B::acked("t49", FULL);
    let before = b.files();
    let rows: Vec<(&str, Break)> = vec![
        ("gateRetries", |c| c.gate_retries = 11),
        ("gateRetries", |c| c.gate_retries = -1),
        ("test[0].timeoutMinutes", |c| c.test[0].timeout_minutes = 0),
        ("test[0].timeoutMinutes", |c| c.test[0].timeout_minutes = 61),
        ("test[0].name", |c| c.test[0].name = "x".repeat(81)),
        ("test[0].name", |c| c.test[0].name = " a".to_owned()),
        ("test[0].name", |c| c.test[0].name = String::new()),
        ("test[0].name", |c| c.test[0].name = "a\u{7}b".to_owned()),
        ("test[1].name", |c| {
            c.test.push(check("unit tests", "c", ".", 10));
        }),
        ("constraint[0].name", |c| {
            c.constraint[0].name = "unit tests".to_owned();
        }),
        ("test[0].command", |c| c.test[0].command = "x".repeat(501)),
        ("test[0].command", |c| c.test[0].command = "a\nb".to_owned()),
        ("test[0].command", |c| c.test[0].command = String::new()),
        ("test[0].folder", |c| c.test[0].folder = "../x".to_owned()),
        ("test[0].folder", |c| c.test[0].folder = "./src".to_owned()),
        ("test[0].folder", |c| c.test[0].folder = String::new()),
        ("install", |c| c.install = "x".repeat(501)),
        ("install", |c| c.install = "a\nb".to_owned()),
        ("install", |c| c.install = " ".to_owned()),
        ("criteria", |c| c.criteria = "x".repeat(1001)),
        ("criteria", |c| c.criteria = "a\rb".to_owned()),
        ("criteria", |c| c.criteria = "a\u{85}b".to_owned()),
        ("test", |c| {
            c.test = (0..21)
                .map(|i| check(&format!("n{i}"), "c", ".", 10))
                .collect();
        }),
        ("testFiles", |c| {
            c.test_files = (0..201).map(|i| format!("g{i}")).collect();
        }),
        ("testFiles[1]", |c| c.test_files[1] = "x".repeat(301)),
        ("checkConfig[0]", |c| {
            c.check_config[0] = "a/../b".to_owned();
        }),
        ("criticalPaths[0]", |c| {
            c.critical_paths[0] = "C:/x".to_owned();
        }),
        ("copyIgnored[0]", |c| c.copy_ignored[0] = "!x".to_owned()),
        ("criteria", |c| {
            c.test_files[0] = String::new();
            c.criteria = "a\rb".to_owned();
        }),
        ("test[0].timeoutMinutes", |c| {
            c.test[0].timeout_minutes = 0;
            c.test.push(check("", "c", ".", 10));
        }),
    ];
    let mut wrong = Vec::new();
    for (i, (field, f)) in rows.into_iter().enumerate() {
        let mut config = full();
        f(&mut config);
        let got = b.set(b.hash().as_deref(), &config);
        if !matches!(&got, Err(E::Invalid { field: Some(f) }) if f == field) {
            wrong.push(format!("row {i}, {field}: {got:?}"));
        }
    }
    assert_eq!(b.files(), before);
    assert_eq!(b.told(), []);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// T-O1-49, 15 (C5, Z11, W5): a lone CR right before a CRLF is refused as any lone CR is.
#[test]
fn t49_cr_before_crlf() {
    let b = B::acked("t49-cr", FULL);
    let before = b.files();
    let config = ProjectConfig {
        criteria: "a\r\r\nb".to_owned(),
        ..full()
    };
    let got = b.set(b.hash().as_deref(), &config);
    assert_eq!(b.files(), before);
    let field = match &got {
        Err(E::Invalid { field }) => field.as_deref(),
        _ => None,
    };
    assert_eq!(field, Some("criteria"), "{got:?}");
}

/// T-O1-49 (O1-Q10): `defaultMode = "auto"` is written without asking about Auto.
#[test]
fn t49_auto_is_accepted() {
    let b = B::acked("t49-auto", FULL);
    let config = ProjectConfig {
        default_mode: ChatMode::Auto,
        ..full()
    };
    b.set_ok(&config);
    assert_eq!(b.get().config, Some(config));
    assert_eq!(b.get().status.state, S::Ok);
}

/// T-O1-50 (W5, Z5, C8): a rendered file of exactly 1 MiB is written; one byte more is refused without a field.
#[test]
fn t50_rendered_size() {
    let values = |glob: usize| ProjectConfig {
        test_files: strings(&["a", &"x".repeat(glob)]),
        ..ProjectConfig::default()
    };
    let text = "v = 1\ntestFiles = [\"a\"]\n";
    let b = B::new("t50-small");
    let grows = b.edit(text, &values(200)).len() - text.len();
    let b = B::acked("t50", &padded(text, MIB - grows));
    let before = b.files();
    let got = b.set(b.hash().as_deref(), &values(201));
    assert!(matches!(got, Err(E::Invalid { field: None })), "{got:?}");
    assert_eq!(b.files(), before);
    assert_eq!(b.told(), []);
    b.set_ok(&values(200));
    assert_eq!(b.bytes().len(), MIB);
    let got = b.get();
    assert_eq!((got.status.state, got.config), (S::Ok, Some(values(200))));
}

/// T-O1-51 (W3, P2, O1-Q7): nothing is written while held or unreadable, and the checks come in P2's order.
#[test]
fn t51_held() {
    let b = B::acked("t51", SMALL);
    b.put(FULL);
    assert_eq!(b.view().state, S::ChangedOutside);
    b.clear();
    let before = b.files();
    let current = b.hash();
    for base in [current.as_deref(), Some("0"), None] {
        let got = b.set(base, &full());
        assert!(matches!(got, Err(E::Held)), "{base:?}: {got:?}");
    }
    let bad = ProjectConfig {
        gate_retries: 11,
        ..full()
    };
    assert_eq!(refused(&b, &bad).as_deref(), Some("gateRetries"));
    assert_eq!(b.files(), before);
    assert_eq!(b.told(), []);

    b.put("v = = 1");
    let before = b.files();
    let got = b.set(b.hash().as_deref(), &full());
    assert!(matches!(got, Err(E::Unreadable)), "{got:?}");
    assert_eq!(b.files(), before);
    assert_eq!(b.told(), [(C::Read, S::Unreadable)]);
    let held = hold(&b.cfg(), 0);
    let got = b.set(None, &full());
    drop(held);
    assert!(matches!(got, Err(E::Unreadable)), "{got:?}");
    assert_eq!(b.files(), before);
    b.remove();
    std::fs::create_dir(b.cfg()).expect("a folder in its place");
    let got = b.set(None, &full());
    assert!(matches!(got, Err(E::Unreadable)), "{got:?}");
    assert!(b.cfg().is_dir());
    b.no_temp();
}

/// T-O1-52 (W4, N5, O1-Q7): a stale `baseHash` writes and tells nothing.
#[test]
fn t52_stale_base() {
    let b = B::acked("t52", SMALL);
    let h0 = b.hash();
    b.set_ok(&full());
    b.clear();
    let before = b.files();
    for base in [h0.as_deref(), None, Some(""), Some("zz")] {
        let got = b.set(base, &small());
        assert!(matches!(got, Err(E::HashMismatch)), "{base:?}: {got:?}");
    }
    let upper = b.hash().expect("hash").to_uppercase();
    let got = b.set(Some(&upper), &small());
    assert!(matches!(got, Err(E::HashMismatch)), "{got:?}");
    assert_eq!(b.files(), before);
    let none = B::new("t52-none");
    let got = none.set(h0.as_deref(), &small());
    assert!(matches!(got, Err(E::HashMismatch)), "{got:?}");
    assert_eq!(none.names(), Vec::<String>::new());
    assert_eq!((b.told(), none.told()), (vec![], vec![]));
}

/// T-O1-59, 61 (P3, H2): an acknowledge records the file exactly, once, and a restart keeps it.
#[test]
fn t59_acknowledge() {
    let mut b = B::new("t59");
    let text = bom_crlf(FULL);
    b.put(&text);
    assert_eq!(b.get().status.state, S::ChangedOutside);
    b.clear();
    let from = svapna_store::rfc3339_utc(SystemTime::now());
    b.ack();
    let to = svapna_store::rfc3339_utc(SystemTime::now());
    let state = b.st_json();
    let keys: Vec<&String> = state.as_object().expect("an object").keys().collect();
    assert_eq!(keys.len(), 4, "{keys:?}");
    assert_eq!(state["v"], 1);
    assert_eq!(state["hash"], sha(text.as_bytes()));
    assert_eq!(state["text"], text);
    let at = state["at"].as_str().expect("at").to_owned();
    assert!(from <= at && at <= to, "{from} {at} {to}");
    assert_eq!(b.told(), [(C::Acknowledged, S::Ok)]);
    let view = b.view();
    assert_eq!(view.current, Some(full()));
    assert_eq!(view.acknowledged, view.current);
    let before = b.files();
    b.ack();
    assert_eq!(b.files(), before, "again is a no-op");
    assert_eq!(b.told(), []);
    b.restart();
    assert_eq!(b.view().state, S::Ok);
    assert_eq!(b.told(), []);
    let none = B::new("t59-none");
    none.ack();
    assert_eq!(none.names(), Vec::<String>::new());
    assert_eq!(none.told(), []);
}

/// T-O1-60 (P3, P2.4 R7, N5): only the hash of the file as it is can be acknowledged.
#[test]
fn t60_other_hash() {
    let b = B::acked("t60", SMALL);
    b.put(FULL);
    let h1 = b.get().status.hash;
    b.clear();
    let second = format!("{FULL}# more\n");
    b.put(&second);
    let before = b.files();
    let ack = |hash: Option<&str>| b.book.acknowledge(&b.p, hash);
    assert!(matches!(ack(h1.as_deref()), Err(E::HashMismatch)));
    let status = &b.statuses()[0];
    assert_eq!(status.hash, Some(sha(second.as_bytes())));
    assert!(status.changes.as_ref().is_some_and(|c| !c.is_empty()));
    assert_eq!(b.told(), [(C::Read, S::ChangedOutside)]);
    for hash in [Some("00"), None] {
        assert!(matches!(ack(hash), Err(E::HashMismatch)), "{hash:?}");
    }
    assert_eq!(b.files(), before);
    assert_eq!(b.told(), []);
    b.ack();
    b.clear();
    for hash in [h1.as_deref(), None] {
        assert!(matches!(ack(hash), Err(E::HashMismatch)), "ok: {hash:?}");
    }
    assert_eq!(b.told(), []);
}

/// T-O1-62 (P3, O1-Q7): an unreadable file can't be acknowledged with any hash.
#[test]
fn t62_unreadable() {
    let b = B::acked("t62", SMALL);
    let known = b.hash();
    let state = kept(&b.st());
    let refuse = |kind: K, hashes: &[Option<&str>]| {
        for hash in hashes {
            let got = b.book.acknowledge(&b.p, *hash);
            assert!(matches!(got, Err(E::Unreadable)), "{kind:?} {hash:?}");
        }
        assert_eq!(b.statuses()[0].problem.as_ref().map(|p| p.kind), Some(kind));
        assert_eq!(b.told(), [(C::Read, S::Unreadable)], "{kind:?}");
        assert_eq!(kept(&b.st()), state);
    };
    for (text, kind) in [
        ("v = = 1", K::Syntax),
        ("v = 1\ngateRetries = 11\n", K::InvalidValue),
    ] {
        b.put(text);
        let own = b.hash();
        refuse(kind, &[own.as_deref(), None, known.as_deref()]);
    }
    b.put(vec![b'#'; MIB + 1]);
    refuse(K::TooLarge, &[None]);
    b.put(SMALL);
    b.view();
    b.clear();
    let held = hold(&b.cfg(), 0);
    refuse(K::Locked, &[None, known.as_deref()]);
    drop(held);
    b.view();
    b.clear();
    b.remove();
    std::fs::create_dir(b.cfg()).expect("a folder in its place");
    refuse(K::Io, &[None]);
}

/// T-O1-63 (H7, P3, I1, O1-Q6): an acknowledged deletion is as if the file had never been.
#[test]
fn t63_acknowledged_deletion() {
    for state_gone in [false, true] {
        let mut b = B::acked("t63", SMALL);
        b.remove();
        assert_eq!(b.view().state, S::ChangedOutside);
        b.clear();
        if state_gone {
            std::fs::remove_file(b.st()).expect("remove the state file");
        }
        b.book.acknowledge(&b.p, None).expect("acknowledge");
        assert_eq!(b.names(), Vec::<String>::new());
        let status = &b.statuses()[0];
        assert_eq!((status.exists, &status.hash), (false, &None));
        assert_eq!(b.told(), [(C::Acknowledged, S::Ok)]);
        let view = b.view();
        assert_eq!(view.current, Some(ProjectConfig::default()));
        assert_eq!(view.acknowledged, None);
        b.restart();
        let view = b.view();
        assert_eq!((view.state, view.exists), (S::Ok, false));
        assert_eq!(b.told(), []);
    }
}
