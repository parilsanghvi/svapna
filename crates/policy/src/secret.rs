//! The secret file-name rules (R5), the same as P1.4 R4 and H19 to H21, at any location (W4).

use crate::path::{NormPath, is_sep};

const SECRET_FOLDERS: [&str; 3] = [".ssh", ".aws", ".gnupg"];
const SECRET_NAMES: [&str; 6] = [
    ".envrc",
    ".npmrc",
    ".pypirc",
    ".netrc",
    "_netrc",
    ".git-credentials",
];
const SECRET_EXTENSIONS: [&str; 7] = [".pem", ".key", ".pfx", ".p12", ".ppk", ".kdbx", ".keystore"];
const SECRET_PREFIXES: [&str; 3] = ["id_rsa", "id_ed25519", "id_ecdsa"];

/// Substrings every secret name holds one of, lower-cased: a cheap filter before the full check.
const SIGNALS: [&str; 15] = [
    "env",
    "pem",
    "key",
    "pfx",
    "p12",
    "ppk",
    "kdbx",
    "id_",
    "npmrc",
    "pypirc",
    "netrc",
    "credentials",
    "ssh",
    "aws",
    "gnupg",
];

/// Whether lower-cased text could hold a secret name at all.
pub(crate) fn may_hold_secret(lower: &str) -> bool {
    SIGNALS.iter().any(|s| lower.contains(s))
}

/// Whether `name` (already lower-cased) ends with `suffix`.
fn has_suffix(name: &str, suffix: &str) -> bool {
    name.len() >= suffix.len()
        && name
            .get(name.len() - suffix.len()..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
}

/// The rules on a name already lower-cased with trailing dots and spaces stripped (H20).
fn is_secret_key(n: &str) -> bool {
    n == ".env"
        || n.starts_with(".env.")
        || SECRET_FOLDERS.contains(&n)
        || SECRET_NAMES.contains(&n)
        || SECRET_EXTENSIONS.iter().any(|e| has_suffix(n, e))
        || SECRET_PREFIXES.iter().any(|p| n.starts_with(p))
        || (n.starts_with("credentials") && has_suffix(n, ".json"))
}

/// Whether a name matches a secret file or folder rule; a folder named like a secret file counts too (H19).
pub(crate) fn is_secret_name(name: &str) -> bool {
    let n = name.trim_end_matches([' ', '.']).to_lowercase();
    may_hold_secret(&n) && is_secret_key(&n)
}

/// Whether any component of a repo-relative path, with either separator, is secret: every rule against every component (O5 I9, O7 D3, D6).
#[must_use]
pub fn is_secret_path(repo_relative: &str) -> bool {
    repo_relative.split(is_sep).any(is_secret_name)
}

/// Whether any component of a normalised path is secret.
pub(crate) fn is_secret_norm(path: &NormPath) -> bool {
    path.keys()
        .iter()
        .skip(1)
        .any(|k| may_hold_secret(k) && is_secret_key(k))
}

/// Whether any separator-split component of `text` is secret.
fn has_secret_component(text: &str) -> Option<String> {
    text.split(is_sep)
        .find(|c| !c.is_empty() && is_secret_name(c))
        .map(str::to_owned)
}

/// A5: the word, and each piece of it split at `=`, `@`, `,` and `:`, checked by component.
pub(crate) fn secret_in_word(word: &str) -> Option<String> {
    if !may_hold_secret(&word.to_lowercase()) {
        return None;
    }
    if let Some(hit) = has_secret_component(word) {
        return Some(hit);
    }
    word.split(['=', '@', ',', ':'])
        .find_map(has_secret_component)
}
