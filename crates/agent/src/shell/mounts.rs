//! Git Bash's mount table (B3, P2.1 I3), from Git for Windows' built-in mounts and its `etc\fstab`.

use std::collections::HashSet;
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
    /// The mount point of every `fstab` line, whatever its kind, other than a drive prefix of `/` (P2.1 I3).
    #[serde(default)]
    pub points: Vec<String>,
    /// Whether any `fstab` or `fstab.d` line puts the drives somewhere other than `/`; bash reads only some of those files, so any such line counts (P2.1 I3).
    #[serde(default)]
    pub drives_elsewhere: bool,
    /// Whether an `fstab` or `fstab.d` file exists but could not be read, so the table is unknown.
    #[serde(default)]
    pub damaged: bool,
}

impl Mounts {
    /// The table P2.1's engine maps (I3): whatever `fstab` mounts, and the drives unless their prefix is `/`, stay unresolvable.
    #[must_use]
    pub fn policy(&self) -> MountTable {
        let mut unknown = self.points.clone();
        if self.cygdrive != "/" && !unknown.contains(&self.cygdrive) {
            unknown.push(self.cygdrive.clone());
        }
        if self.damaged {
            unknown = vec!["/".to_owned()];
        }
        MountTable {
            git_root: self.root.to_string_lossy().into_owned(),
            drives_at_root: !self.damaged && !self.drives_elsewhere && self.cygdrive == "/",
            unknown,
        }
    }
}

/// The mounts of the install at `install`, from `etc\fstab` then every file in `etc\fstab.d`; a missing `fstab` leaves the runtime's defaults, an unreadable file marks the table damaged.
#[must_use]
pub fn read_mounts(install: &Path) -> Mounts {
    let etc = install.join("etc");
    let mut damaged = false;
    let mut mounts = parse_fstab(install, &read_text(&etc.join("fstab"), &mut damaged));
    match std::fs::read_dir(etc.join("fstab.d")) {
        Ok(entries) => {
            let mut files = Vec::new();
            for entry in entries {
                match entry {
                    Ok(e) => files.push(e.path()),
                    Err(_) => damaged = true,
                }
            }
            files.sort();
            for file in files {
                parse_lines(&mut mounts, &read_text(&file, &mut damaged), false);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => damaged = true,
    }
    mounts.damaged = damaged;
    mounts
}

fn read_text(file: &Path, damaged: &mut bool) -> String {
    match std::fs::read(file) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                *damaged = true;
            }
            String::new()
        }
    }
}

/// [`read_mounts`] over the text of `etc\fstab`; `/tmp` and `usertemp` lines are left out of the mapped mounts, since the live `/tmp` depends on other MSYS processes (P2.1 I3).
#[must_use]
pub fn parse_fstab(install: &Path, fstab: &str) -> Mounts {
    let mut mounts = Mounts {
        root: install.to_path_buf(),
        bin: install.join("usr").join("bin"),
        cygdrive: DEFAULT_CYGDRIVE.to_owned(),
        extra: Vec::new(),
        points: Vec::new(),
        drives_elsewhere: false,
        damaged: false,
    };
    parse_lines(&mut mounts, fstab, true);
    mounts
}

/// Adds one file's lines; bash reads only the `fstab.d` file of its own user, so an `fstab.d` drive prefix can move the drives off `/` but never put them there (P2.1 I3).
fn parse_lines(mounts: &mut Mounts, text: &str, main: bool) {
    let mut seen: HashSet<String> = mounts
        .points
        .iter()
        .map(|p| p.to_ascii_lowercase())
        .collect();
    for line in text.lines() {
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
        let kind = kind.to_ascii_lowercase();
        if (kind != "cygdrive" || posix != "/") && seen.insert(posix.to_ascii_lowercase()) {
            mounts.points.push(posix.to_owned());
        }
        if kind == "cygdrive" && posix != "/" {
            mounts.drives_elsewhere = true;
        }
        match kind.as_str() {
            "cygdrive" if main => posix.clone_into(&mut mounts.cygdrive),
            "cygdrive" | "usertemp" => {}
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
