//! Where the Gemini key lives (K1 to K5, D2, V17): an injectable
//! [`KeyStore`], with the Windows Credential Manager implementation
//! ([`WindowsKeyStore`], through keyring-core and
//! windows-native-keyring-store) and an in-memory one for tests
//! ([`MemoryKeyStore`]).
//!
//! The entry's service is `svapna` and its user is `gemini-<the 12-character
//! home hash>` (K1), so a daemon with its own `SVAPNA_HOME` never touches
//! the real entry. Errors never carry the key or anything read from the
//! store.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use svapna_protocol::Secret;

/// The keychain service name of every svapna entry (K1).
pub const SERVICE: &str = "svapna";

/// The Windows credential persistence: `Local` is `CRED_PERSIST_LOCAL_MACHINE`
/// in windows-native-keyring-store, so the key never roams.
pub const PERSISTENCE: &str = "Local";

/// The longest key accepted, in bytes (V17).
pub const MAX_KEY_BYTES: usize = 512;

/// One keychain entry: service and user.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyEntry {
    /// The service name.
    pub service: String,
    /// The user name.
    pub user: String,
}

impl KeyEntry {
    /// Any entry.
    #[must_use]
    pub fn new(service: &str, user: &str) -> Self {
        Self {
            service: service.to_owned(),
            user: user.to_owned(),
        }
    }

    /// The Gemini key's entry for a svapna home (K1): service `svapna`,
    /// user `gemini-<home_hash>`.
    #[must_use]
    pub fn gemini(home_hash: &str) -> Self {
        Self::new(SERVICE, &format!("gemini-{home_hash}"))
    }
}

/// Why the store failed. Fixed text only: never the key, never store data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStoreError {
    /// The store could not be reached or refused access.
    Unavailable,
    /// The stored value is not a usable key.
    BadValue,
    /// The store failed in some other way.
    Failed,
}

impl fmt::Display for KeyStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "the credential store could not be reached",
            Self::BadValue => "the stored key is not usable",
            Self::Failed => "the credential store failed",
        })
    }
}

impl std::error::Error for KeyStoreError {}

/// A place to keep keys.
pub trait KeyStore: Send + Sync {
    /// The key in `entry`, or `None` when nothing is stored.
    ///
    /// # Errors
    ///
    /// Fails if the store cannot be read.
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError>;

    /// Stores `key` in `entry`, replacing any key there.
    ///
    /// # Errors
    ///
    /// Fails if the store cannot be written.
    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError>;

    /// Deletes `entry`. Deleting a missing entry is not an error.
    ///
    /// # Errors
    ///
    /// Fails if the store cannot be written.
    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError>;
}

/// The Windows Credential Manager, through keyring-core with the
/// windows-native-keyring-store crate (K1). Each entry is a generic
/// credential with the store's default target name (`<user>.<service>`),
/// written with local-machine persistence (`CRED_PERSIST_LOCAL_MACHINE`, the
/// store's `Local`), so the key never roams with a domain profile.
#[derive(Clone)]
pub struct WindowsKeyStore {
    store: Arc<keyring_core::CredentialStore>,
}

impl fmt::Debug for WindowsKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WindowsKeyStore")
    }
}

impl WindowsKeyStore {
    /// Opens the Windows store.
    ///
    /// # Errors
    ///
    /// Fails if the store cannot be created.
    pub fn new() -> Result<Self, KeyStoreError> {
        let store = windows_native_keyring_store::Store::new().map_err(map_error)?;
        Ok(Self { store })
    }

    fn entry(&self, entry: &KeyEntry) -> Result<keyring_core::Entry, KeyStoreError> {
        let modifiers = HashMap::from([("persistence", PERSISTENCE)]);
        keyring_core::Entry::new_in_store_with_modifiers(
            &self.store,
            &entry.service,
            &entry.user,
            &modifiers,
        )
        .map_err(map_error)
    }
}

impl KeyStore for WindowsKeyStore {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        match self.entry(entry)?.get_password() {
            Ok(key) => Ok(Some(Secret::new(key))),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(map_error(e)),
        }
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        self.entry(entry)?
            .set_password(key.expose())
            .map_err(map_error)
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        match self.entry(entry)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(map_error(e)),
        }
    }
}

/// Maps a keyring error to fixed text. The error is dropped unformatted:
/// some variants carry the raw stored bytes.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the error is consumed so its contents are dropped here"
)]
fn map_error(error: keyring_core::Error) -> KeyStoreError {
    match error {
        keyring_core::Error::NoStorageAccess(_) | keyring_core::Error::NoDefaultStore => {
            KeyStoreError::Unavailable
        }
        keyring_core::Error::BadEncoding(_) | keyring_core::Error::BadDataFormat(..) => {
            KeyStoreError::BadValue
        }
        _ => KeyStoreError::Failed,
    }
}

/// An in-memory store for tests (D2). Cheap to clone; clones share entries.
#[derive(Clone, Default)]
pub struct MemoryKeyStore {
    entries: Arc<Mutex<HashMap<KeyEntry, Secret>>>,
}

impl fmt::Debug for MemoryKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MemoryKeyStore")
    }
}

impl MemoryKeyStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many entries are stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<KeyEntry, Secret>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl KeyStore for MemoryKeyStore {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        Ok(self.lock().get(entry).cloned())
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        self.lock().insert(entry.clone(), key.clone());
        Ok(())
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        self.lock().remove(entry);
        Ok(())
    }
}

/// Why a key was refused (V17). Fixed text only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRejection {
    /// Nothing but whitespace.
    Empty,
    /// Holds something other than printable ASCII.
    NotPrintableAscii,
    /// Longer than [`MAX_KEY_BYTES`].
    TooLong,
}

impl fmt::Display for KeyRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "the key is empty",
            Self::NotPrintableAscii => "the key holds characters other than printable ASCII",
            Self::TooLong => "the key is longer than 512 bytes",
        })
    }
}

impl std::error::Error for KeyRejection {}

/// Checks a key as `provider.setKey` and `svapna-set-key` take it (K2, V17):
/// surrounding whitespace (Unicode included) is trimmed; the result must be
/// non-empty, printable ASCII only (`!` to `~`, and space), and at most 512
/// bytes.
///
/// # Errors
///
/// Returns why the key was refused.
pub fn validate_key(raw: &str) -> Result<Secret, KeyRejection> {
    let key = raw.trim();
    if key.is_empty() {
        return Err(KeyRejection::Empty);
    }
    if !key.bytes().all(|b| (b' '..=b'~').contains(&b)) {
        return Err(KeyRejection::NotPrintableAscii);
    }
    if key.len() > MAX_KEY_BYTES {
        return Err(KeyRejection::TooLong);
    }
    Ok(Secret::new(key.to_owned()))
}
