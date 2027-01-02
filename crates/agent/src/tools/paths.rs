//! Path containment, secrets and svapna home (P1.4 R3, R4, G6, F3, N2): lexical, links, final path.

use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use svapna_winsys::fsinfo;

use super::text::MAX_RESULT_TOKENS;

/// Why a path was refused or could not be used; the text is what the model sees (V4).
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
    /// Whether this is a refusal (not a missing path or a failed read), for the `display` line.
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
    /// The path relative to the chat folder, with forward slashes; empty for the folder itself.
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

/// Whether the project's permission rules keep a walk's entry from being shown; the flag is true for a link (O7 D6).
pub type RefusedEntry = Arc<dyn Fn(&Path, bool) -> bool + Send + Sync>;

/// An onboarding run's rule for each entry of a walk (O7 D6).
#[derive(Clone)]
struct EntryRule(RefusedEntry);

impl fmt::Debug for EntryRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EntryRule")
    }
}

/// The folder a chat's tools may reach, where relative paths start, and svapna home, all as final paths.
#[derive(Debug, Clone)]
pub struct Sandbox {
    folder: Option<PathBuf>,
    folder_key: Vec<String>,
    base: Option<PathBuf>,
    base_key: Vec<String>,
    home_key: Vec<String>,
    exempt_key: Option<Vec<String>>,
    entry_rule: Option<EntryRule>,
    result_tokens: usize,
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

/// A name as secret matching sees it: lower-cased, trailing dots and spaces stripped (H20).
fn match_form(name: &str) -> String {
    name.trim_end_matches([' ', '.']).to_lowercase()
}

/// Whether a name is a secret by R4's file rules (case-insensitive, H20, H21).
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

/// Whether a name makes an entry and everything under it secret, by a folder or file rule (R4, H19).
#[must_use]
pub fn is_secret_name(name: &str) -> bool {
    is_secret_folder_name(name) || is_secret_file_name(name)
}

/// Whether any component of a final path matches a folder or file rule (R4, H19).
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

/// Applies one component as Windows does; `..` never pops past the drive.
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

/// `\\?\C:\x` or `\??\C:\x` to `C:\x` (a local target, H16); anything else unchanged.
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

/// Whether a path is remote, device or verbatim by two leading separators in any mix (R3, G6).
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

/// Only verbatim or NT forms naming a drive are local; other such forms are refused unopened (G6, H16).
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

/// Follows every link on an absolute drive path as P1.4 does: each target checked before it is followed, remote and device targets refused unopened (G6, H39).
/// # Errors
/// The [`PathError`] that refused it, or [`PathError::NotFound`].
pub fn follow_path(path: &Path) -> Result<PathBuf, PathError> {
    let text = path.to_string_lossy();
    let text = strip_drive_verbatim(&text);
    let b = text.as_bytes();
    if !(b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') {
        return Err(PathError::Device);
    }
    let mut stack = vec![text[..2].to_owned()];
    for part in text[2..].split(is_sep) {
        push_part(&mut stack, part)?;
    }
    if fsinfo::is_on_remote_drive(&build(&stack[..1])) {
        return Err(PathError::Remote);
    }
    Sandbox::follow_links(stack, 1)
}

impl Sandbox {
    /// A folder that cannot be opened makes every tool call fail with [`PathError::FolderUnavailable`].
    #[must_use]
    pub fn new(folder: &Path, home: &Path) -> Self {
        Self::with_base(folder, folder, home)
    }

    /// A sandbox reaching `root` whose relative paths start at `base` (P2.2 T3); `base` outside `root` falls back to `root`.
    #[must_use]
    pub fn with_base(root: &Path, base: &Path, home: &Path) -> Self {
        let folder = fsinfo::final_path(root).ok();
        let folder_key = folder.as_deref().map_or_else(Vec::new, key);
        let base = fsinfo::final_path(base)
            .ok()
            .filter(|b| !folder_key.is_empty() && key(b).starts_with(&folder_key))
            .or_else(|| folder.clone());
        let home = fsinfo::final_path(home).unwrap_or_else(|_| home.to_path_buf());
        Self {
            base_key: base.as_deref().map_or_else(Vec::new, key),
            base,
            folder_key,
            folder,
            home_key: key(&home),
            exempt_key: None,
            entry_rule: None,
            result_tokens: MAX_RESULT_TOKENS,
        }
    }

    /// A sandbox reaching only `target`, a final path the permission engine allowed outside the workspace (P2.4 T5); relative paths still start at `base`.
    #[must_use]
    pub fn outside(target: &Path, base: &Path, home: &Path) -> Self {
        let mut sandbox = Self::with_base(target, target, home);
        if let Ok(base) = fsinfo::final_path(base) {
            sandbox.base_key = key(&base);
            sandbox.base = Some(base);
        }
        sandbox
    }

    /// Lets this exact final path past the secret check, once a user rule unblocked it (P2.1 E1, P2.4 T5).
    #[must_use]
    pub fn exempt_secret(mut self, path: &Path) -> Self {
        self.exempt_key = Some(key(path));
        self
    }

    /// Caps each tool's result for the model at this many tokens (b5 BM4).
    #[must_use]
    pub const fn with_result_tokens(mut self, tokens: usize) -> Self {
        self.result_tokens = tokens;
        self
    }

    /// The most tokens of a tool's result for the model.
    #[must_use]
    pub const fn result_tokens(&self) -> usize {
        self.result_tokens
    }

    /// Applies `refused` to every entry a walk visits, and the one secret-path helper too (O7 D6).
    #[must_use]
    pub fn with_entry_rule(mut self, refused: RefusedEntry) -> Self {
        self.entry_rule = Some(EntryRule(refused));
        self
    }

    /// Whether walks count what the entry rule and the secret check skip (O7 D6).
    #[must_use]
    pub fn counts_skips(&self) -> bool {
        self.entry_rule.is_some()
    }

    /// Whether the entry rule keeps a walk's entry from being shown.
    #[must_use]
    pub fn refuses_entry(&self, path: &Path, link: bool) -> bool {
        self.entry_rule.as_ref().is_some_and(|r| r.0(path, link))
    }

    /// Whether a walk's entry is secret by the helper the entry rule goes with (O7 D3, D6).
    #[must_use]
    pub fn is_ruled_secret(&self, path: &Path) -> bool {
        self.entry_rule.is_some() && svapna_policy::is_secret_path(&self.relative(path))
    }

    /// Where relative paths start.
    #[must_use]
    pub fn base(&self) -> Option<&Path> {
        self.base.as_deref()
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

    /// A path relative to where relative paths start, with forward slashes; a path elsewhere stays absolute.
    #[must_use]
    pub fn relative(&self, path: &Path) -> String {
        let Some(base) = &self.base else {
            return String::new();
        };
        if !key(path).starts_with(&self.base_key) {
            return path.to_string_lossy().into_owned();
        }
        let skip = base.components().count();
        path.components()
            .skip(skip)
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }

    /// Step 1: an outside spelling may name an inside path (8.3, junction, H29); the final path decides.
    fn lexical(&self, input: &str) -> Result<(Vec<String>, bool), PathError> {
        check_form(input)?;
        let base = self.base.as_ref().ok_or(PathError::FolderUnavailable)?;
        let absolute = input.len() >= 3 && input.as_bytes()[1] == b':';
        let mut stack: Vec<String> = Vec::new();
        let parts: Vec<&str> = if absolute {
            stack.push(input[..2].to_owned());
            input[3..].split(is_sep).collect()
        } else {
            for c in base.components() {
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

    /// Step 2 (G6, H39): each link target is checked before it is followed; remote ones are never opened.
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

    /// Whether a path as given, before any link is followed, is secret by the policy's helper (O7 D3).
    #[must_use]
    pub fn names_secret(&self, input: &str) -> bool {
        self.lexical(input)
            .is_ok_and(|(stack, _)| svapna_policy::is_secret_path(&self.relative(&build(&stack))))
    }

    /// Containment alone, secrets aside: a path nothing exists at is placed by its nearest existing folder (O7 D1).
    /// # Errors
    /// The [`PathError`] that refused it: an outside path, or a form that names none inside.
    pub fn contained(&self, input: &str) -> Result<(), PathError> {
        let (mut stack, inside) = self.lexical(input)?;
        if !inside && fsinfo::is_on_remote_drive(&build(&stack[..1])) {
            return Err(PathError::Remote);
        }
        while stack.len() > 1 {
            let found = Self::follow_links(stack.clone(), 1)
                .and_then(|p| fsinfo::final_path(&p).map_err(|e| io_error(&e)));
            match found {
                Ok(path) if self.contains(&path) => return Ok(()),
                Ok(_) => return Err(PathError::Outside),
                Err(PathError::NotFound) => {
                    // A link to nothing: answering "not found" would tell what exists outside.
                    if fsinfo::entry_info(&build(&stack))
                        .is_ok_and(fsinfo::EntryInfo::is_name_surrogate)
                    {
                        return Err(PathError::Outside);
                    }
                    stack.pop();
                }
                Err(e) if e.is_refusal() => return Err(e),
                Err(e) => {
                    return if inside {
                        Err(e)
                    } else {
                        Err(PathError::Outside)
                    };
                }
            }
        }
        Err(PathError::Outside)
    }

    /// Checks a tool path (R3, R4, G6, F3, H29, H39) and opens it, for data when `read` (H35).
    /// # Errors
    /// The [`PathError`] that refused it, or [`PathError::NotFound`] when nothing exists there.
    pub fn resolve(&self, input: &str, read: bool) -> Result<Resolved, PathError> {
        let (stack, inside) = self.lexical(input)?;
        // Secrets and svapna home by name too, before any file-system call (fail closed).
        self.readable(&build(&stack))?;
        // An outside spelling that does not exist or fails is refused as outside, never "not found".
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
        // Step 3: one open; the handle's final long path decides (R3, H29, H35).
        let opened = fsinfo::open(&walked, read).map_err(|e| outside_error(io_error(&e)))?;
        self.check_opened(&opened)?;
        let rel = self.relative(&opened.final_path);
        Ok(Resolved {
            path: opened.final_path.clone(),
            rel,
            opened,
        })
    }

    /// The checks on an opened handle's final path (R3, R4, F3, H35).
    /// # Errors
    /// The [`PathError`] that refused it.
    pub fn check_opened(&self, opened: &fsinfo::Opened) -> Result<(), PathError> {
        let path = &opened.final_path;
        if !self.contains(path) {
            return Err(PathError::Outside);
        }
        self.readable(path)
    }

    /// Whether a final path inside the folder may be read; for walk entries, which cross no link (G7).
    /// # Errors
    /// [`PathError::SvapnaHome`] or [`PathError::Secret`].
    pub fn readable(&self, path: &Path) -> Result<(), PathError> {
        if self.in_home(path) {
            Err(PathError::SvapnaHome)
        } else if is_secret_path(path) && self.exempt_key.as_ref() != Some(&key(path)) {
            Err(PathError::Secret)
        } else {
            Ok(())
        }
    }
}
