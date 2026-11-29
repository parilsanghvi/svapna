//! The handshake token (H2, H3, K17, A14, A19).

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::path::Path;

use subtle::ConstantTimeEq as _;
use svapna_ipc::home::{daemon_dir, token_path};
use svapna_protocol::Secret;
use svapna_winsys::security::create_owner_only_file;

/// Random bytes in a token (at least 32, H2).
const TOKEN_BYTES: usize = 32;

/// A fresh random token, hex-encoded (H2).
///
/// # Errors
///
/// Fails if the system random source fails.
pub fn generate() -> io::Result<Secret> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(|_| io::Error::other("the system random source failed"))?;
    let mut hex = String::with_capacity(TOKEN_BYTES * 2);
    for byte in bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(Secret::new(hex))
}

/// Writes the token to `<home>\daemon\token`: into a temp file created with
/// an access list that grants the current user only, before the token is
/// written into it, then renamed over the token file (H2, K17).
///
/// # Errors
///
/// Fails if the temp file cannot be created, written or renamed.
pub fn write(home: &Path, token: &Secret) -> io::Result<()> {
    let tmp = daemon_dir(home).join(format!("token.{}.tmp", std::process::id()));
    match fs::remove_file(&tmp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let result = (|| {
        let mut file = create_owner_only_file(&tmp)?;
        file.write_all(token.expose().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, token_path(home))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Deletes the token file (L3). A missing file is fine.
pub fn remove(home: &Path) {
    let _ = fs::remove_file(token_path(home));
}

/// Compares a presented token with the daemon's in constant time (H3, A19).
#[must_use]
pub fn matches(expected: &Secret, presented: &str) -> bool {
    expected
        .expose()
        .as_bytes()
        .ct_eq(presented.as_bytes())
        .into()
}
