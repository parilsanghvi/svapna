//! Builds and how they compare (H5, K1, K2, K3, L3, C3).

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One build of a daemon or client (H5, K1): its crate semver and its
/// `buildId`, the full git commit hash of the source tree at build time, plus
/// `-dirty` for uncommitted changes, or `unknown` without git (K2, K32).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuildVersion {
    /// The crate version, a semver string.
    pub semver: String,
    /// The exact build.
    pub build_id: String,
}

impl BuildVersion {
    /// True if `semver` is a valid semver string.
    #[must_use]
    pub fn has_valid_semver(&self) -> bool {
        semver::Version::parse(&self.semver).is_ok()
    }
}

/// How a daemon's build relates to a client's (C3, L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonAge {
    /// Same semver and same `buildId`.
    Same,
    /// Lower semver, or the same semver with a different `buildId` (K3: two
    /// such builds each count the other as older).
    Older,
    /// Higher semver.
    Newer,
}

/// Compares a daemon's build with a client's (C3, L3, K3). Semver order is
/// semver precedence (build metadata ignored).
///
/// # Errors
///
/// Fails if either semver string is not valid semver.
pub fn daemon_age(
    daemon: &BuildVersion,
    client: &BuildVersion,
) -> Result<DaemonAge, semver::Error> {
    let d = semver::Version::parse(&daemon.semver)?;
    let c = semver::Version::parse(&client.semver)?;
    Ok(match d.cmp_precedence(&c) {
        Ordering::Greater => DaemonAge::Newer,
        Ordering::Equal if daemon.build_id == client.build_id => DaemonAge::Same,
        Ordering::Less | Ordering::Equal => DaemonAge::Older,
    })
}
