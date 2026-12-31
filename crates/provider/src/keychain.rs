//! Where the providers' keys live (K1 to K5, D2, V17); errors never carry the key or anything read.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use svapna_protocol::{ProviderId, Secret};

use crate::secrets::Secrets;
use crate::types::{AuthCause, ProviderError};

/// The keychain service name of every svapna entry (K1).
pub const SERVICE: &str = "svapna";

/// `CRED_PERSIST_LOCAL_MACHINE` in windows-native-keyring-store, so the key never roams.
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

    /// The Gemini key's entry for a svapna home (K1): service `svapna`, user `gemini-<home_hash>`.
    #[must_use]
    pub fn gemini(home_hash: &str) -> Self {
        Self::new(SERVICE, &format!("gemini-{home_hash}"))
    }

    /// The Claude key's entry for a svapna home (Claude C3 K1): service `svapna`, user `claude-<home_hash>`.
    #[must_use]
    pub fn claude(home_hash: &str) -> Self {
        Self::new(SERVICE, &format!("claude-{home_hash}"))
    }
}

/// Reads a provider's key for one request (K3, K4) and hides it from then on; a store failure is logged, and for Gemini treated as no key.
pub(crate) fn read_key(
    provider: ProviderId,
    keys: &dyn KeyStore,
    entry: &KeyEntry,
    secrets: &Secrets,
) -> Result<Secret, ProviderError> {
    let missing = ProviderError::AuthFailed {
        cause: AuthCause::KeyMissing,
    };
    match keys.get(entry) {
        Ok(Some(key)) if !key.expose().is_empty() => {
            secrets.add(&key);
            Ok(key)
        }
        Ok(_) => Err(missing),
        Err(e) => {
            tracing::warn!(error = %e, "the {} key could not be read", provider.name());
            Err(match provider {
                ProviderId::Gemini => missing,
                ProviderId::Claude => ProviderError::AuthFailed {
                    cause: AuthCause::KeyUnreadable,
                },
            })
        }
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
    /// # Errors
    /// Fails if the store cannot be read.
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError>;

    /// Stores `key` in `entry`, replacing any key there.
    /// # Errors
    /// Fails if the store cannot be written.
    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError>;

    /// Deletes `entry`; a missing entry is not an error.
    /// # Errors
    /// Fails if the store cannot be written.
    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError>;
}

/// The Windows Credential Manager via keyring-core (K1): generic credentials, local-machine persistence.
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
    /// # Errors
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

/// Maps a keyring error to fixed text, unformatted: some variants carry the raw stored bytes.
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

/// Trims a key and checks it is 1 to 512 bytes of printable ASCII (K2, V17).
/// # Errors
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

/// Why a usable text isn't this provider's API key (Claude C3 K3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WrongKey {
    /// An admin key or a login token of Claude's maker.
    NotAnApiKey,
    /// A Claude key given for Gemini.
    WrongProvider,
    /// Anything but a Claude key given for Claude.
    NotAClaudeKey,
}

/// Whether `key` can be `provider`'s API key, by its beginning alone (Claude C3 K3).
/// # Errors
/// Returns why it can't.
pub fn check_key(provider: ProviderId, key: &Secret) -> Result<(), WrongKey> {
    const NO_API_KEYS: [&str; 2] = ["sk-ant-admin", "sk-ant-oat"];
    let key = key.expose();
    if NO_API_KEYS.iter().any(|start| key.starts_with(start)) {
        return Err(WrongKey::NotAnApiKey);
    }
    match (provider, key.starts_with("sk-ant-")) {
        (ProviderId::Gemini, true) => Err(WrongKey::WrongProvider),
        (ProviderId::Claude, false) => Err(WrongKey::NotAClaudeKey),
        (ProviderId::Gemini, false) | (ProviderId::Claude, true) => Ok(()),
    }
}
