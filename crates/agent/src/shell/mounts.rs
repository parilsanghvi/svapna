//! Git Bash's mount table (B3, P2.1 I3), from Git for Windows' built-in mounts and its `etc\fstab`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use svapna_policy::MountTable;

/// The MSYS2 runtime's drive prefix when `etc\fstab` sets none.
const DEFAULT_CYGDRIVE: &str = "/cygdrive";

/// One extra mount from `etc\fstab`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mount {
    /// The POSIX path, such as `/data`.
    pub posix: String,
    /// The Windows folder it shows.
    pub windows: PathBuf,
}

/// How Git Bash maps POSIX paths to Windows paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mounts {
    /// `/`: the install folder.
    pub root: PathBuf,
    /// `/bin`: `<install>\usr\bin`.
    pub bin: PathBuf,
    /// The prefix drives sit under: `/` in Git for Windows' own `fstab`, so `C:\` is `/c`.
    pub cygdrive: String,
    /// Any other `fstab` mounts, in file order.
    pub extra: Vec<Mount>,
}

impl Mounts {
    /// The root P2.1's engine maps (I3); `/tmp` is never mapped.
    #[must_use]
    pub fn policy(&self) -> MountTable {
        MountTable {
            git_root: self.root.to_string_lossy().into_owned(),
        }
    }
}

/// The mounts of the install at `install`; a missing or unreadable `fstab` leaves the runtime's defaults.
#[must_use]
pub fn read_mounts(install: &Path) -> Mounts {
    let text = std::fs::read(install.join("etc").join("fstab")).map_or_else(
        |_| String::new(),
        |b| String::from_utf8_lossy(&b).into_owned(),
    );
    parse_fstab(install, &text)
}

/// [`read_mounts`] over the text of `etc\fstab`; `/tmp` and `usertemp` lines are left out, since the live `/tmp` depends on other MSYS processes (P2.1 I3).
#[must_use]
pub fn parse_fstab(install: &Path, fstab: &str) -> Mounts {
    let mut mounts = Mounts {
        root: install.to_path_buf(),
        bin: install.join("usr").join("bin"),
        cygdrive: DEFAULT_CYGDRIVE.to_owned(),
        extra: Vec::new(),
    };
    for line in fstab.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<String> = line.split_whitespace().map(unescape).collect();
        let [spec, posix, kind, ..] = fields.as_slice() else {
            continue;
        };
        let posix = posix.trim_end_matches('/');
        let posix = if posix.is_empty() { "/" } else { posix };
        match kind.to_ascii_lowercase().as_str() {
            "cygdrive" => posix.clone_into(&mut mounts.cygdrive),
            "usertemp" => {}
            _ if posix.eq_ignore_ascii_case("/tmp") => {}
            _ => {
                let windows = PathBuf::from(spec.replace('/', "\\"));
                if !windows.is_absolute() {
                    continue;
                }
                match posix {
                    "/" => mounts.root = windows,
                    "/bin" => mounts.bin = windows,
                    _ => mounts.extra.push(Mount {
                        posix: posix.to_owned(),
                        windows,
                    }),
                }
            }
        }
    }
    mounts
}

/// `fstab`'s octal escapes, such as `\040` for a space.
fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && i + 3 < bytes.len()
            && bytes[i + 1..=i + 3]
                .iter()
                .all(|b| (b'0'..=b'7').contains(b))
        {
            let value = u32::from(bytes[i + 1] - b'0') * 64
                + u32::from(bytes[i + 2] - b'0') * 8
                + u32::from(bytes[i + 3] - b'0');
            out.push(u8::try_from(value).unwrap_or(b'?'));
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
