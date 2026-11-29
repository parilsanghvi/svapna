//! The one keychain test D2 allows (T-P1.3-124): the real Windows Credential
//! Manager, on the fixed entry service `svapna`, user `gemini-test` only,
//! deleted in teardown whether the test passes or fails. Every other test
//! uses the in-memory store.

use svapna_protocol::Secret;
use svapna_provider::{KeyEntry, KeyStore as _, WindowsKeyStore};

use super::support::canary_key;

fn test_entry() -> KeyEntry {
    KeyEntry::new("svapna", "gemini-test")
}

/// The credential's target name in the store: `<user>.<service>`.
const TARGET: &str = "gemini-test.svapna";

/// Deletes the fixed test entry when dropped, so a failing assertion still
/// cleans up.
struct Teardown(WindowsKeyStore);

impl Drop for Teardown {
    fn drop(&mut self) {
        let _ = self.0.delete(&test_entry());
    }
}

fn cmdkey_list() -> String {
    let out = std::process::Command::new(r"C:\Windows\System32\cmdkey.exe")
        .arg(format!("/list:{TARGET}"))
        .output()
        .expect("cmdkey");
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// T-P1.3-124: write, read back, overwrite, local-machine persistence,
/// delete (K1, D2).
#[test]
fn t124_keychain_fixed_entry() {
    let store = WindowsKeyStore::new().expect("open the Windows store");
    let guard = Teardown(store.clone());
    let entry = test_entry();
    store.delete(&entry).expect("delete leftover");
    assert_eq!(
        store
            .get(&entry)
            .expect("get")
            .map(|s| s.expose().to_owned()),
        None
    );
    let first = canary_key();
    store.set(&entry, &Secret::new(first.clone())).expect("set");
    assert_eq!(
        store
            .get(&entry)
            .expect("get")
            .map(|s| s.expose().to_owned()),
        Some(first.clone())
    );
    let second = canary_key();
    store
        .set(&entry, &Secret::new(second.clone()))
        .expect("overwrite");
    assert_eq!(
        store
            .get(&entry)
            .expect("get")
            .map(|s| s.expose().to_owned()),
        Some(second.clone())
    );
    let listing = cmdkey_list();
    assert!(
        listing
            .lines()
            .any(|l| l.contains("Target:") && l.contains(TARGET)),
        "target not listed: {listing}"
    );
    assert!(
        listing.contains("Local machine persistence"),
        "not saved with local-machine persistence: {listing}"
    );
    assert!(!listing.contains(&second) && !listing.contains(&first));
    store.delete(&entry).expect("delete");
    assert_eq!(
        store
            .get(&entry)
            .expect("get")
            .map(|s| s.expose().to_owned()),
        None
    );
    store
        .delete(&entry)
        .expect("deleting a missing entry is fine");
    drop(guard);
    let after = cmdkey_list();
    assert!(!after.contains("Target:"), "entry left behind: {after}");
}
