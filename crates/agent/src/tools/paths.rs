//! Path containment, secrets and svapna home (P1.4 R3, R4, G6, F3, N2).
//!
//! A tool path is checked in three steps:
//! 1. **Lexical, before any file-system call** (R3): UNC paths (two leading
//!    separators in any mix), device and verbatim paths (`\\?\`, `\\.\`, and
//!    DOS device names such as `NUL`), drive-relative (`C:x`) and
//!    root-relative (`\x`) paths, and alternate data streams (`:` after the
//!    drive part) are refused. The rest is joined to the chat folder's final
//!    path and normalised as Windows does (`.` and `..` collapsed, trailing
//!    dots and spaces dropped). Secret and svapna-home names are refused
//!    here too. A spelling outside the folder may still name a path inside
//!    it (an 8.3 or junction spelling, H29), so it goes on to the final-path
//!    check, but it can only ever be refused as outside, never "not found";
//!    on a network drive it is refused unopened.
//! 2. **Links** (G6, H39): each component is looked at without following
//!    it. A name-surrogate reparse point (junction, symbolic link) has its
//!    target read first, hop by hop along a chain: a remote target (UNC, a
//!    device or non-drive verbatim form, or a drive whose type is remote) is
//!    refused without being opened.
//! 3. **Final path** (R3, R4, H35): the path, with no link left on it, is
//!    opened once, and the handle's final long path (8.3 names expanded)
//!    must be inside the folder, compared case-insensitively component by
//!    component, and be neither a secret (R4) nor inside svapna home (F3).

use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};

use svapna_winsys::fsinfo;

/// Why a path was refused or could not be used. The text is what the model
/// sees (V4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    /// A UNC path, or a link to one.
    Remote,
    /// A device or verbatim path, or a link to one.
    Device,
    /// A drive-relative path such as `C:x`.
    DriveRelative,
    /// A root-relative path such as `\x`.
    RootRelative,
    /// An alternate data stream.
    Stream,
    /// Outside the chat folder.
    Outside,
    /// A secret file (R4).
    Secret,
    /// Inside svapna home (F3).
    SvapnaHome,
    /// A file with more than one hard link (H14).
    HardLinked,
    /// Nothing exists there.
    NotFound,
    /// The chat folder itself could not be opened.
    FolderUnavailable,
    /// Another file-system failure.
    Io(io::ErrorKind),
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Remote => f.write_str("refused: network (UNC) paths are not allowed"),
            Self::Device => f.write_str("refused: device and verbatim paths are not allowed"),
            Self::DriveRelative => {
                f.write_str("refused: drive-relative paths such as C:x are not allowed")
            }
            Self::RootRelative => {
                f.write_str("refused: paths starting with a single \\ or / are not allowed")
            }
            Self::Stream => f.write_str("refused: alternate data streams are not allowed"),
            Self::Outside => f.write_str("refused: the path is outside the chat folder"),
            Self::Secret => f.write_str("refused: this is a secret file and is not readable"),
            Self::SvapnaHome => f.write_str("refused: this is inside svapna's data folder"),
            Self::HardLinked => f.write_str("refused: hard-linked file, not readable"),
            Self::NotFound => f.write_str("not found: nothing exists at this path"),
            Self::FolderUnavailable => f.write_str("the chat folder could not be opened"),
            Self::Io(kind) => write!(f, "the path could not be read ({kind})"),
        }
    }
}

impl std::error::Error for PathError {}

impl PathError {
    /// Whether this is a refusal (as opposed to nothing being there, or a
    /// read failing), for the `display` line.
    #[must_use]
    pub fn is_refusal(&self) -> bool {
        !matches!(self, Self::NotFound | Self::FolderUnavailable | Self::Io(_))
    }
}

fn io_error(e: &io::Error) -> PathError {
    match e.kind() {
        io::ErrorKind::NotFound => PathError::NotFound,
        kind => PathError::Io(kind),
    }
}

/// A path that passed every check, with the handle it was checked on.
#[derive(Debug)]
pub struct Resolved {
    /// The final long path.
    pub path: PathBuf,
    /// The path relative to the chat folder, with forward slashes; empty for
    /// the folder itself.
    pub rel: String,
    /// The handle the checks were made on, for the read (H35).
    pub opened: fsinfo::Opened,
}

/// The lower-cased components of a path, for case-insensitive comparison.
fn key(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// The folder a chat's tools work in, and svapna home, both as final paths.
#[derive(Debug, Clone)]
pub struct Sandbox {
    folder: Option<PathBuf>,
    folder_key: Vec<String>,
    home_key: Vec<String>,
}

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

/// Whether `name` (already lower-cased) ends with `suffix`.
fn has_suffix(name: &str, suffix: &str) -> bool {
    name.len() >= suffix.len()
        && name
            .get(name.len() - suffix.len()..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
}

/// A name as secret matching sees it: lower-cased, with trailing dots and
/// spaces stripped (H20).
fn match_form(name: &str) -> String {
    name.trim_end_matches([' ', '.']).to_lowercase()
}

/// Whether a name is a secret by R4's file rules (case-insensitive, H20,
/// H21).
#[must_use]
pub fn is_secret_file_name(name: &str) -> bool {
    let n = match_form(name);
    n == ".env"
        || n.starts_with(".env.")
        || SECRET_NAMES.contains(&n.as_str())
        || SECRET_EXTENSIONS.iter().any(|e| has_suffix(&n, e))
        || SECRET_PREFIXES.iter().any(|p| n.starts_with(p))
        || (n.starts_with("credentials") && has_suffix(&n, ".json"))
}

/// Whether a folder name is a secret folder by R4's folder rules.
#[must_use]
pub fn is_secret_folder_name(name: &str) -> bool {
    let n = match_form(name);
    SECRET_FOLDERS.contains(&n.as_str())
}

/// Whether a name makes an entry, and everything under it, secret: a
/// folder rule or a file rule (R4, H19).
#[must_use]
pub fn is_secret_name(name: &str) -> bool {
    is_secret_folder_name(name) || is_secret_file_name(name)
}

/// Whether a final path is a secret (R4, H19): any component matches a
/// folder rule or a file rule.
#[must_use]
pub fn is_secret_path(path: &Path) -> bool {
    let names: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    names.iter().any(|n| is_secret_name(n))
}

/// The most link hops followed on one path; Windows' own limit is 63.
const MAX_LINK_HOPS: usize = 63;

/// The path for components whose first is a drive (`C:`).
fn build(comps: &[String]) -> PathBuf {
    let mut path = PathBuf::from(format!("{}\\", comps.first().map_or("", String::as_str)));
    for c in comps.iter().skip(1) {
        path.push(c);
    }
    path
}

/// Applies one path component as Windows does: `.` and empty skipped, `..`
/// pops (never past the drive), trailing dots and spaces dropped.
fn push_part(stack: &mut Vec<String>, part: &str) -> Result<(), PathError> {
    match part {
        "" | "." => {}
        ".." => {
            if stack.len() <= 1 {
                return Err(PathError::Outside);
            }
            stack.pop();
        }
        other => stack.push(other.trim_end_matches([' ', '.']).to_owned()),
    }
    Ok(())
}

/// `\\?\C:\x` or `\??\C:\x` to `C:\x` (a local target, H16); anything else
/// unchanged.
fn strip_drive_verbatim(raw: &str) -> String {
    for prefix in [r"\\?\", r"\??\", "//?/", "/??/"] {
        if let Some(rest) = raw.strip_prefix(prefix) {
            return rest.to_owned();
        }
    }
    raw.to_owned()
}

/// Whether `c` is a path separator.
const fn is_sep(c: char) -> bool {
    c == '\\' || c == '/'
}

/// DOS device names, which Windows opens as devices in any folder.
fn is_device_name(component: &str) -> bool {
    let base = component
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.'])
        .to_uppercase();
    if matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut chars = base.chars();
    let head: String = chars.by_ref().take(3).collect();
    let tail: Vec<char> = chars.collect();
    (head == "COM" || head == "LPT")
        && matches!(tail.as_slice(), [c] if c.is_ascii_digit() || matches!(c, '\u{b9}' | '\u{b2}' | '\u{b3}'))
}

/// Whether a path string is remote, device or verbatim by its first
/// characters (R3, G6): two leading separators in any mix.
fn classify_leading(s: &str) -> Option<PathError> {
    let mut chars = s.chars();
    let (a, b) = (chars.next(), chars.next());
    if a.is_some_and(is_sep) && b.is_some_and(is_sep) {
        let third = chars.next();
        let fourth = chars.next();
        if matches!(third, Some('?' | '.')) && fourth.is_none_or(is_sep) {
            return Some(PathError::Device);
        }
        return Some(PathError::Remote);
    }
    None
}

/// Whether a link target is remote or a device path (G6, H16). A verbatim
/// or NT-form target naming a drive (`\\?\C:\...`, `\??\C:\...`) is local
/// and checked by its final path; `\\?\UNC\...` is remote; any other
/// verbatim, NT or `\\.\` form (volume GUIDs, `GLOBALROOT`, devices) is
/// refused unopened.
fn link_target_refusal(target: &Path) -> Option<PathError> {
    let s = target.to_string_lossy();
    let verbatim = [r"\\?\", r"\??\", "//?/", "/??/"]
        .iter()
        .find_map(|p| s.strip_prefix(p));
    if let Some(rest) = verbatim {
        let mut chars = rest.chars();
        let drive = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.next() == Some(':')
            && chars.next().is_none_or(is_sep);
        if drive {
            return None;
        }
        let unc = rest.get(..3).is_some_and(|h| h.eq_ignore_ascii_case("unc"))
            && rest[3..].starts_with(is_sep);
        return Some(if unc {
            PathError::Remote
        } else {
            PathError::Device
        });
    }
    classify_leading(&s)
}

/// The lexical checks of step 1: the input's form (R3).
fn check_form(input: &str) -> Result<(), PathError> {
    if let Some(e) = classify_leading(input) {
        return Err(e);
    }
    let mut chars = input.chars();
    let first = chars.next();
    if first.is_some_and(is_sep) {
        return Err(PathError::RootRelative);
    }
    let second = chars.next();
    let rest = if first.is_some_and(|c| c.is_ascii_alphabetic()) && second == Some(':') {
        if !chars.next().is_some_and(is_sep) {
            return Err(PathError::DriveRelative);
        }
        &input[2..]
    } else {
        input
    };
    if rest.contains(':') {
        return Err(PathError::Stream);
    }
    for component in rest.split(is_sep) {
        let trimmed = component.trim_end_matches([' ', '.']);
        if trimmed.is_empty() && !component.is_empty() && component != "." && component != ".." {
            // Only dots and spaces, which Windows would rewrite.
            return Err(PathError::Device);
        }
        if !component.is_empty() && is_device_name(component) {
            return Err(PathError::Device);
        }
    }
    Ok(())
}

impl Sandbox {
    /// A sandbox for a chat folder and svapna home, resolving both to final
    /// paths. A folder that cannot be opened makes every tool call fail
    /// with [`PathError::FolderUnavailable`].
    #[must_use]
    pub fn new(folder: &Path, home: &Path) -> Self {
        let folder = fsinfo::final_path(folder).ok();
        let home = fsinfo::final_path(home).unwrap_or_else(|_| home.to_path_buf());
        Self {
            folder_key: folder.as_deref().map_or_else(Vec::new, key),
            folder,
            home_key: key(&home),
        }
    }

    /// The chat folder's final path, if it could be opened.
    #[must_use]
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Whether a final path is inside the chat folder (or is it).
    #[must_use]
    pub fn contains(&self, path: &Path) -> bool {
        !self.folder_key.is_empty() && key(path).starts_with(&self.folder_key)
    }

    /// Whether a final path is inside svapna home (or is it).
    #[must_use]
    pub fn in_home(&self, path: &Path) -> bool {
        !self.home_key.is_empty() && key(path).starts_with(&self.home_key)
    }

    /// The folder-relative form of a path inside the folder, with forward
    /// slashes.
    #[must_use]
    pub fn relative(&self, path: &Path) -> String {
        let Some(folder) = &self.folder else {
            return String::new();
        };
        let skip = folder.components().count();
        path.components()
            .skip(skip)
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }

    /// Step 1: the input's form, then the lexical join and normalisation
    /// (as Windows does: `.` and `..` collapsed, trailing dots and spaces
    /// dropped). Returns the components (the drive first) and whether the
    /// spelling is inside the folder. A spelling outside it may still name
    /// a path inside (an 8.3 or junction spelling, H29): the final path
    /// decides.
    fn lexical(&self, input: &str) -> Result<(Vec<String>, bool), PathError> {
        check_form(input)?;
        let folder = self.folder.as_ref().ok_or(PathError::FolderUnavailable)?;
        let absolute = input.len() >= 3 && input.as_bytes()[1] == b':';
        let mut stack: Vec<String> = Vec::new();
        let parts: Vec<&str> = if absolute {
            stack.push(input[..2].to_owned());
            input[3..].split(is_sep).collect()
        } else {
            for c in folder.components() {
                match c {
                    Component::RootDir => {}
                    other => stack.push(other.as_os_str().to_string_lossy().into_owned()),
                }
            }
            input.split(is_sep).collect()
        };
        for part in parts {
            push_part(&mut stack, part)?;
        }
        let inside = self.contains(&build(&stack));
        Ok((stack, inside))
    }

    /// Step 2 (G6, H39): follows every link on the path hop by hop. Each
    /// name-surrogate reparse point's target is read with `read_link` and
    /// checked before it is followed: a remote target (UNC, a device form,
    /// or a drive whose type is remote) is refused without being opened.
    /// The first `known` components are known to hold no link. Returns the
    /// path spelled with no link left on it.
    fn follow_links(mut comps: Vec<String>, known: usize) -> Result<PathBuf, PathError> {
        let mut i = known.max(1);
        let mut hops = 0;
        while i < comps.len() {
            let current = build(&comps[..=i]);
            let info = fsinfo::entry_info(&current).map_err(|e| io_error(&e))?;
            if !info.is_name_surrogate() {
                i += 1;
                continue;
            }
            hops += 1;
            if hops > MAX_LINK_HOPS {
                return Err(PathError::Io(io::ErrorKind::Other));
            }
            let target = fsinfo::link_target(&current).map_err(|e| io_error(&e))?;
            if let Some(refusal) = link_target_refusal(&target) {
                return Err(refusal);
            }
            let target = strip_drive_verbatim(&target.to_string_lossy());
            let mut next: Vec<String> = Vec::new();
            let bytes = target.as_bytes();
            let target_absolute = bytes.len() >= 2 && bytes[1] == b':';
            let rest: &str = if target_absolute {
                next.push(target[..2].to_owned());
                &target[2..]
            } else if target.starts_with(is_sep) {
                // Root-relative: the link's own drive.
                next.push(comps[0].clone());
                &target
            } else {
                // Relative to the folder holding the link.
                next.extend(comps[..i].iter().cloned());
                &target
            };
            for part in rest.split(is_sep) {
                push_part(&mut next, part)?;
            }
            if fsinfo::is_on_remote_drive(&build(&next)) {
                return Err(PathError::Remote);
            }
            next.extend(comps[i + 1..].iter().cloned());
            comps = next;
            i = 1;
        }
        Ok(build(&comps))
    }

    /// Checks a tool path (R3, R4, G6, F3, H29, H39) and opens it: for
    /// reading data when `read`, else for attributes only. Returns the
    /// handle with its final path (H35).
    ///
    /// # Errors
    ///
    /// The [`PathError`] that refused it, or [`PathError::NotFound`] when
    /// nothing exists there.
    pub fn resolve(&self, input: &str, read: bool) -> Result<Resolved, PathError> {
        let (stack, inside) = self.lexical(input)?;
        // Secrets and svapna home by name too, before any file-system call
        // (fail closed; the final path is checked again below).
        self.readable(&build(&stack))?;
        // A spelling outside the folder that turns out not to exist, or that
        // fails on the way, is refused as outside, never "not found".
        let outside_error = |e: PathError| {
            if inside || e.is_refusal() {
                e
            } else {
                PathError::Outside
            }
        };
        let known = if inside {
            self.folder_key.len().saturating_sub(1)
        } else {
            if fsinfo::is_on_remote_drive(&build(&stack[..1])) {
                return Err(PathError::Remote);
            }
            1
        };
        let walked = Self::follow_links(stack, known).map_err(outside_error)?;
        // Step 3: open once; the final long path comes from the handle the
        // caller then reads (H35), and decides (R3, H29).
        let opened = fsinfo::open(&walked, read).map_err(|e| outside_error(io_error(&e)))?;
        self.check_opened(&opened)?;
        let rel = self.relative(&opened.final_path);
        Ok(Resolved {
            path: opened.final_path.clone(),
            rel,
            opened,
        })
    }

    /// The checks on an opened handle's final path: inside the folder, not
    /// in svapna home, not a secret (R3, R4, F3, H35).
    ///
    /// # Errors
    ///
    /// The [`PathError`] that refused it.
    pub fn check_opened(&self, opened: &fsinfo::Opened) -> Result<(), PathError> {
        let path = &opened.final_path;
        if !self.contains(path) {
            return Err(PathError::Outside);
        }
        self.readable(path)
    }

    /// Whether a final path inside the folder may be read: neither a secret
    /// nor inside svapna home. Used for entries found by a walk, which
    /// never crosses a link (G7).
    ///
    /// # Errors
    ///
    /// [`PathError::SvapnaHome`] or [`PathError::Secret`].
    pub fn readable(&self, path: &Path) -> Result<(), PathError> {
        if self.in_home(path) {
            Err(PathError::SvapnaHome)
        } else if is_secret_path(path) {
            Err(PathError::Secret)
        } else {
            Ok(())
        }
    }
}
