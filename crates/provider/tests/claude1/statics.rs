//! What the provider's own sources must hold (the parts of T-C1-05, 07 and 08 that only the source can show); the scans of every crate are in the policy crate's `a1`.

use std::path::Path;

use crate::a2::repo;

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// N4: the client reqwest builds follows nothing, repeats nothing and speaks https only.
#[test]
fn t05_t07_how_the_client_is_built() {
    let text = read(&repo().join("crates/provider/src/transport.rs"));
    for line in [
        ".redirect(reqwest::redirect::Policy::none())",
        ".retry(reqwest::retry::never())",
        ".https_only(true)",
        ".connect_timeout(CONNECT_TIMEOUT)",
    ] {
        assert_eq!(text.matches(line).count(), 1, "{line}");
    }
    assert_eq!(text.matches("reqwest::Client::builder()").count(), 1);
    assert_eq!(text.matches("set_sensitive(true)").count(), 1);
}

/// T-C1-08's plant: the fixture recorder with a list of its own.
#[test]
fn t08_the_recorder_uses_the_one_list() {
    let text = read(&repo().join("crates/provider/src/bin/record_fixture.rs"));
    for call in ["scrub(", "scrub_chunks(", "contains_key("] {
        let uses: Vec<&str> = text.split(call).skip(1).collect();
        assert!(!uses.is_empty(), "{call}");
        for after in uses {
            let line = after.lines().next().expect("a line");
            assert!(line.contains("&secrets)"), "{call}{line}");
        }
    }
}
