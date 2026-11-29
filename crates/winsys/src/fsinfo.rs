//! File-system facts the read tools need (P1.4 R3, R4, G6 to G8, H14, H35):
//! an entry's attributes, reparse tag and hard-link count; the final path of
//! an opened handle; and a link's target read without opening the target.
//!
//! [`open`] opens a path once and answers everything from that handle, so
//! the tools check and then read the same file: a swap between the check
//! and the read cannot escape (H35). Opening never reads data, and a handle
//! opened only for attributes (`FILE_READ_ATTRIBUTES`) does not download a
//! cloud placeholder.

use std::fs::File;
use std::io;
use std::mem::{size_of, zeroed};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ,
    FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FileAttributeTagInfo, GetDriveTypeW, GetFileInformationByHandle,
    GetFileInformationByHandleEx, GetFinalPathNameByHandleW, OPEN_EXISTING, VOLUME_NAME_DOS,
};

use crate::wide;

/// The name-surrogate bit of a reparse tag: set for junctions, symbolic
/// links and other tags that point at another name
/// (`IsReparseTagNameSurrogate`).
const NAME_SURROGATE_BIT: u32 = 0x2000_0000;

/// An entry's attributes, reparse tag and hard-link count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryInfo {
    /// The Windows file attributes.
    pub attributes: u32,
    /// The reparse tag, when the entry is a reparse point.
    pub reparse_tag: Option<u32>,
    /// The number of hard links to the file (1 for an ordinary file).
    pub links: u32,
}

impl EntryInfo {
    /// Builds the facts from raw attributes, a reparse tag and a link count.
    #[must_use]
    pub fn from_raw(attributes: u32, reparse_tag: u32, links: u32) -> Self {
        Self {
            attributes,
            reparse_tag: (attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0).then_some(reparse_tag),
            links,
        }
    }

    /// Whether the entry is a folder.
    #[must_use]
    pub fn is_directory(self) -> bool {
        self.attributes & FILE_ATTRIBUTE_DIRECTORY != 0
    }

    /// Whether the entry is a reparse point of any kind.
    #[must_use]
    pub fn is_reparse_point(self) -> bool {
        self.reparse_tag.is_some()
    }

    /// Whether the entry is a name-surrogate reparse point: a junction, a
    /// symbolic link or another link to a different name (G6, G7).
    #[must_use]
    pub fn is_name_surrogate(self) -> bool {
        self.reparse_tag
            .is_some_and(|tag| tag & NAME_SURROGATE_BIT != 0)
    }

    /// Whether reading the file's data would download it first: an
    /// online-only cloud placeholder (an "online-only" `OneDrive` file) or an offline
    /// file (R1, G8). Never true for a folder.
    #[must_use]
    pub fn is_online_only(self) -> bool {
        !self.is_directory()
            && self.attributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_OFFLINE)
                != 0
    }

    /// Whether the file has more than one hard link (H14). Never true for a
    /// folder.
    #[must_use]
    pub fn is_hard_linked(self) -> bool {
        !self.is_directory() && self.links > 1
    }
}

/// `GetDriveTypeW`'s value for a network drive (`DRIVE_REMOTE`).
const DRIVE_REMOTE: u32 = 4;

/// The verbatim (`\\?\`) form of a path, so paths over 260 characters open
/// (P1.4 list t100). The path is made absolute and normalised first
/// (`GetFullPathNameW`, which touches no file), since a verbatim path is
/// passed to the file system as written. A path already in verbatim or
/// device form is left as it is.
///
/// # Errors
///
/// Fails if the path cannot be made absolute.
pub fn verbatim(path: &Path) -> io::Result<PathBuf> {
    let raw = path.as_os_str().to_string_lossy();
    if raw.starts_with(r"\\?\") || raw.starts_with(r"\\.\") || raw.starts_with(r"\??\") {
        return Ok(path.to_path_buf());
    }
    let full = std::path::absolute(path)?;
    let full_raw = full.as_os_str().to_string_lossy().into_owned();
    if let Some(rest) = full_raw.strip_prefix(r"\\") {
        if rest.starts_with(r"?\") || rest.starts_with(r".\") {
            return Ok(full);
        }
        return Ok(PathBuf::from(format!(r"\\?\UNC\{rest}")));
    }
    Ok(PathBuf::from(format!(r"\\?\{full_raw}")))
}

/// Whether `path` sits on a network drive: a UNC path, or a drive letter
/// whose type is remote (a mapped network drive, P1.4 H39). Only the drive
/// root is asked about; nothing on it is opened. A relative path counts as
/// not remote.
#[must_use]
pub fn is_on_remote_drive(path: &Path) -> bool {
    let raw = path.as_os_str().to_string_lossy();
    let raw = raw
        .strip_prefix(r"\\?\")
        .or_else(|| raw.strip_prefix(r"\??\"))
        .unwrap_or(&raw);
    if raw
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case(r"UNC\"))
    {
        return true;
    }
    let mut chars = raw.chars();
    let (Some(letter), Some(':')) = (chars.next(), chars.next()) else {
        return raw.starts_with(r"\\") || raw.starts_with("//");
    };
    if !letter.is_ascii_alphabetic() {
        return false;
    }
    let root = wide(std::ffi::OsStr::new(&format!(r"{letter}:\")));
    // SAFETY: `root` is a NUL-terminated drive root that outlives the call.
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    kind == DRIVE_REMOTE
}

/// Opens `path` sharing everything. `read` asks for read access (to read
/// the file's data later); otherwise attributes only. With `follow: false`
/// a reparse point itself is opened, not its target. Folders open too.
fn open_handle(path: &Path, read: bool, follow: bool) -> io::Result<OwnedHandle> {
    let name = wide(verbatim(path)?.as_os_str());
    let mut flags = FILE_FLAG_BACKUP_SEMANTICS;
    if !follow {
        flags |= FILE_FLAG_OPEN_REPARSE_POINT;
    }
    let access = if read {
        FILE_GENERIC_READ
    } else {
        FILE_READ_ATTRIBUTES
    };
    // SAFETY: `name` is NUL-terminated and outlives the call; a null
    // security-attributes pointer and template handle are allowed.
    let handle: HANDLE = unsafe {
        CreateFileW(
            name.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            flags,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` is a valid handle just opened and owned by nobody
    // else; `OwnedHandle` closes it once.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.cast()) })
}

/// The facts of an open handle.
fn handle_info(handle: &OwnedHandle) -> io::Result<EntryInfo> {
    let mut tag = FILE_ATTRIBUTE_TAG_INFO {
        FileAttributes: 0,
        ReparseTag: 0,
    };
    let size = u32::try_from(size_of::<FILE_ATTRIBUTE_TAG_INFO>()).unwrap_or(u32::MAX);
    // SAFETY: the handle is valid for the call; `tag` is a writable buffer
    // of exactly the size passed, matching the information class.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            handle.as_raw_handle().cast(),
            FileAttributeTagInfo,
            (&raw mut tag).cast(),
            size,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: an all-zero BY_HANDLE_FILE_INFORMATION is a valid value of
    // this plain-data struct.
    let mut by_handle: BY_HANDLE_FILE_INFORMATION = unsafe { zeroed() };
    // SAFETY: the handle is valid; `by_handle` is a writable struct of the
    // type the call fills.
    let ok =
        unsafe { GetFileInformationByHandle(handle.as_raw_handle().cast(), &raw mut by_handle) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(EntryInfo::from_raw(
        tag.FileAttributes,
        tag.ReparseTag,
        by_handle.nNumberOfLinks,
    ))
}

/// The final path of an open handle, in drive-letter form.
fn handle_final_path(handle: &OwnedHandle) -> io::Result<PathBuf> {
    let mut buf: Vec<u16> = vec![0; 512];
    loop {
        let cap = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        // SAFETY: the handle is valid; `buf` is writable for `cap` UTF-16
        // units.
        let len = unsafe {
            GetFinalPathNameByHandleW(
                handle.as_raw_handle().cast(),
                buf.as_mut_ptr(),
                cap,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        };
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        if len < buf.len() {
            buf.truncate(len);
            break;
        }
        // Too small: `len` is the size needed, including the terminator.
        buf.resize(len + 1, 0);
    }
    Ok(PathBuf::from(strip_verbatim(&String::from_utf16_lossy(
        &buf,
    ))))
}

/// `\\?\C:\x` to `C:\x` and `\\?\UNC\server\share` to `\\server\share`;
/// anything else unchanged.
fn strip_verbatim(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.to_owned()
    }
}

/// The attributes, reparse tag and link count of `path` itself, without
/// following a link (G6, G7, H14, H17).
///
/// # Errors
///
/// Fails if the entry does not exist or cannot be opened for attributes.
pub fn entry_info(path: &Path) -> io::Result<EntryInfo> {
    handle_info(&open_handle(path, false, false)?)
}

/// The final path `path` resolves to, links followed, with long names (8.3
/// names expanded) and the drive-letter form: `C:\repo\src` rather than
/// `\\?\C:\repo\src`. A path on a network share comes back as
/// `\\server\share\...`. Opening for attributes only reads nothing.
///
/// # Errors
///
/// Fails if the path does not exist or cannot be opened for attributes.
pub fn final_path(path: &Path) -> io::Result<PathBuf> {
    handle_final_path(&open_handle(path, false, true)?)
}

/// A path opened once, links followed, with everything the checks need
/// taken from the same handle (H35).
#[derive(Debug)]
pub struct Opened {
    /// The handle, as a `File` (reading a folder's handle fails).
    pub file: File,
    /// The final long path of the handle.
    pub final_path: PathBuf,
    /// The opened entry's facts.
    pub info: EntryInfo,
}

/// Opens `path`, links followed, and reads its final path and facts from
/// the handle. `read` opens it for reading data; otherwise for attributes
/// only. Nothing is read.
///
/// # Errors
///
/// Fails if the path does not exist or cannot be opened.
pub fn open(path: &Path, read: bool) -> io::Result<Opened> {
    let handle = open_handle(path, read, true)?;
    let final_path = handle_final_path(&handle)?;
    let info = handle_info(&handle)?;
    Ok(Opened {
        file: File::from(handle),
        final_path,
        info,
    })
}

/// The target a link at `path` names, read from the link itself without
/// opening the target (G6). For a junction or an absolute symbolic link the
/// target comes back in its user form (`C:\x`, or `\\server\share\x` for a
/// network target); a relative symbolic link comes back relative.
///
/// # Errors
///
/// Fails if `path` is not a link or cannot be read.
pub fn link_target(path: &Path) -> io::Result<PathBuf> {
    // std reads the reparse data with the link itself opened (it never
    // opens the target).
    std::fs::read_link(path)
}
