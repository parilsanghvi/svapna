//! svapna home, its files, and the pipe name derived from it (P1.1 Terms,
//! S1, K14, K15, K30, K31).

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The environment variable that replaces the default home (a test seam;
/// the app never sets it).
pub const HOME_ENV: &str = "SVAPNA_HOME";

/// The home folder's name inside the user profile.
pub const HOME_DIR_NAME: &str = ".svapna";

/// Resolves svapna home from the value of `SVAPNA_HOME` (if set) and the
/// user profile folder (K15, K31). Pure: an empty value counts as unset, and
/// then the home is `.svapna` inside `profile_dir`.
#[must_use]
pub fn resolve_home(svapna_home: Option<&OsStr>, profile_dir: &Path) -> PathBuf {
    match svapna_home {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => profile_dir.join(HOME_DIR_NAME),
    }
}

/// Resolves svapna home for this process: `SVAPNA_HOME` from the environment
/// and the profile folder from the Windows Known Folder API, through
/// [`resolve_home`].
///
/// # Errors
///
/// Fails with [`io::ErrorKind::InvalidInput`] if `SVAPNA_HOME` is set but is
/// not an absolute path (P1.2 S42), or if the profile folder cannot be
/// found.
pub fn current_home() -> io::Result<PathBuf> {
    let profile = svapna_winsys::folders::profile_dir()?;
    let env = std::env::var_os(HOME_ENV);
    let home = resolve_home(env.as_deref(), &profile);
    if !home.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "SVAPNA_HOME is not an absolute path",
        ));
    }
    Ok(home)
}

/// The default svapna home, `.svapna` in the user profile folder, ignoring
/// `SVAPNA_HOME` (K15). The daemon logs there when `SVAPNA_HOME` is invalid
/// (P1.2 S42).
///
/// # Errors
///
/// Fails if the profile folder cannot be found.
pub fn default_home() -> io::Result<PathBuf> {
    Ok(resolve_home(None, &svapna_winsys::folders::profile_dir()?))
}

/// `<home>\daemon`, which holds the token file.
#[must_use]
pub fn daemon_dir(home: &Path) -> PathBuf {
    home.join("daemon")
}

/// `<home>\daemon\token` (H2).
#[must_use]
pub fn token_path(home: &Path) -> PathBuf {
    daemon_dir(home).join("token")
}

/// `<home>\logs`.
#[must_use]
pub fn logs_dir(home: &Path) -> PathBuf {
    home.join("logs")
}

/// `<home>\logs\daemon.log`, the daemon's diagnostics log (L5).
#[must_use]
pub fn log_path(home: &Path) -> PathBuf {
    logs_dir(home).join("daemon.log")
}

/// Normalises a final path from the file system into the canonical home
/// string of K14: strips a `\\?\` prefix (a `\\?\UNC\server\share` path
/// becomes `\\server\share`), removes trailing separators, and lower-cases it
/// with Unicode lower-casing (K30). Pure.
#[must_use]
pub fn normalize_final_path(raw: &str) -> String {
    let stripped = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.to_owned()
    };
    stripped.trim_end_matches(['\\', '/']).to_lowercase()
}

/// The canonical home string of K14: creates the folder if missing, resolves
/// it to its final path through the file system (junctions, symlinks and 8.3
/// names resolved), then applies [`normalize_final_path`].
///
/// # Errors
///
/// Fails if the folder cannot be created or resolved.
pub fn canonical_home(home: &Path) -> io::Result<String> {
    std::fs::create_dir_all(home)?;
    let resolved = std::fs::canonicalize(home)?;
    Ok(normalize_final_path(&resolved.to_string_lossy()))
}

/// The home hash of a canonical home string (S1, K14): the first 12 hex
/// characters of the SHA-256 of its UTF-8 bytes. Pure. It names the pipe
/// (S1) and the home-scoped keychain entry (P1.3 K1).
#[must_use]
pub fn home_hash(canonical_home: &str) -> String {
    let digest = Sha256::digest(canonical_home.as_bytes());
    let mut hex = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// The home hash for `home` (K14), through [`canonical_home`] and
/// [`home_hash`]. Creates the home folder if missing.
///
/// # Errors
///
/// Fails if the home cannot be created or resolved.
pub fn home_hash_for(home: &Path) -> io::Result<String> {
    Ok(home_hash(&canonical_home(home)?))
}

/// The pipe name for a user SID and a canonical home string (S1). Pure:
/// `\\.\pipe\svapna-<SID>-<the home hash>`.
#[must_use]
pub fn pipe_name(user_sid: &str, canonical_home: &str) -> String {
    format!(r"\\.\pipe\svapna-{user_sid}-{}", home_hash(canonical_home))
}

/// The pipe name for `home` and the current user (S1), through
/// [`canonical_home`] and [`pipe_name`]. Creates the home folder if missing.
///
/// # Errors
///
/// Fails if the home cannot be created or resolved, or the current user's
/// SID cannot be read.
pub fn pipe_name_for_home(home: &Path) -> io::Result<String> {
    let canonical = canonical_home(home)?;
    let sid = svapna_winsys::security::current_user_sid()?;
    Ok(pipe_name(&sid, &canonical))
}
