//! KS and SWEEP themselves: a sweep that finds nothing anywhere would let every key case pass.

use svapna_protocol::Secret;
use svapna_provider::{KeyEntry, KeyStore as _, KeyStoreError};

use crate::ks::{Ks, Op, long_key};
use crate::sweep::form_in;

const VALUE: &str = "TESTONLY-key-a+b/c \"d\" 9";

fn entry(name: &str) -> KeyEntry {
    KeyEntry::new("svapna", name)
}

fn secret(text: &str) -> Secret {
    Secret::new(text.to_owned())
}

#[test]
fn sweep_finds_every_form() {
    let wide = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let rows: [(&str, Vec<u8>); 12] = [
        ("plain", format!("x{VALUE}y").into_bytes()),
        ("small", VALUE.to_lowercase().into_bytes()),
        ("in JSON", br#"{"k":"TESTONLY-key-a+b/c \"d\" 9"}"#.to_vec()),
        ("UTF-16", wide(VALUE)),
        (
            "in an address",
            b"?t=TESTONLY-key-a%2Bb%2Fc%20%22d%22%209&x=1".to_vec(),
        ),
        (
            "in an address, small",
            b"?t=testonly-key-a%2bb%2fc%20%22d%22%209&x=1".to_vec(),
        ),
        (
            "Base64, alone",
            b"VEVTVE9OTFkta2V5LWErYi9jICJkIiA5".to_vec(),
        ),
        (
            "Base64, one byte before",
            b"eFRFU1RPTkxZLWtleS1hK2IvYyAiZCIgOQ==".to_vec(),
        ),
        (
            "Base64, two bytes before",
            b"eHlURVNUT05MWS1rZXktYStiL2MgImQiIDk=".to_vec(),
        ),
        (
            "Base64, text on both sides",
            b"eFRFU1RPTkxZLWtleS1hK2IvYyAiZCIgOXl6".to_vec(),
        ),
        (
            "hex",
            b"544553544f4e4c592d6b65792d612b622f6320226422203900".to_vec(),
        ),
        (
            "JSON escapes",
            VALUE
                .bytes()
                .flat_map(|b| format!("\\u00{b:02x}").into_bytes())
                .collect(),
        ),
    ];
    for (name, bytes) in rows {
        assert!(form_in(VALUE, &bytes).is_some(), "{name}");
    }
    assert_eq!(form_in(VALUE, b"TESTONLY-key-a+b/c"), None);
    assert_eq!(form_in(VALUE, b""), None);
}

#[test]
fn ks_refuses_what_windows_refuses() {
    let ks = Ks::default();
    let set = |text: &str| ks.set(&entry("a"), &secret(text));
    assert_eq!(set(&"x".repeat(1_280)), Ok(()));
    assert_eq!(set(&"x".repeat(1_281)), Err(KeyStoreError::Failed));
    assert_eq!(set(&"\u{1F511}".repeat(640)), Ok(()));
    assert_eq!(set(&"\u{1F511}".repeat(641)), Err(KeyStoreError::Failed));
}

#[test]
fn ks_fails_and_runs_steps_at_the_nth_call() {
    let ks = Ks::default();
    let set = |name: &str| ks.set(&entry(name), &secret("text")).is_ok();
    ks.fail_at(Op::Write, 2, KeyStoreError::Failed);
    assert_eq!([set("a"), set("b"), set("c")], [true, false, true]);
    ks.fail_from(Op::Write, 2, KeyStoreError::Failed);
    assert_eq!([set("d"), set("e"), set("f")], [true, false, false]);
    assert!(ks.get(&entry("a")).is_ok_and(|found| found.is_some()));
    ks.heal();
    let before = std::sync::Arc::new(std::sync::Mutex::new(Ks::default()));
    let (kept, live) = (before.clone(), ks.clone());
    ks.run_at(Op::Delete, 1, move || {
        *kept.lock().expect("lock") = live.image();
    });
    ks.delete(&entry("a")).expect("delete");
    assert_eq!(before.lock().expect("lock").names(), ["a", "c", "d"]);
    assert_eq!(ks.names(), ["c", "d"]);
}

#[test]
fn ks_finds_the_pieces_of_a_value() {
    let ks = Ks::default();
    let (key, other) = (long_key(3_000, 1), long_key(3_000, 2));
    for (name, text) in [
        ("a", &key[..1_200]),
        ("b", &key[1_200..2_400]),
        ("c", &other[13..900]),
    ] {
        ks.set(&entry(name), &secret(text)).expect("set");
    }
    assert_eq!(ks.holding(&key), ["a", "b"]);
    assert_eq!(key.len(), 3_000);
}
